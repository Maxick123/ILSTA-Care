//! Explicitly reviewed, local-only feedback. No background upload or arbitrary file access.
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

use regex::Regex;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::storage::StorageError;

const MAX_REPORTS: usize = 32;
const MAX_FILE: u64 = 20 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextAttachment {
    pub name: String,
    pub text: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FeedbackDraft {
    pub summary: String,
    pub description: String,
    pub attachment: Option<TextAttachment>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FeedbackReport {
    pub id: String,
    pub created_at_unix_ms: u64,
    pub summary: String,
    pub description: String,
    pub attachment: Option<TextAttachment>,
}

#[derive(Clone, Debug, Serialize)]
pub struct FeedbackPreview {
    pub draft: FeedbackDraft,
    pub redacted: bool,
}

fn patterns() -> &'static [Regex; 4] {
    static PATTERNS: OnceLock<[Regex; 4]> = OnceLock::new();
    PATTERNS.get_or_init(|| {
        [
            Regex::new(r"(?i)\b[a-z0-9._%+\-]+@[a-z0-9.\-]+\.[a-z]{2,}\b").unwrap(),
            Regex::new(r"(?i)\b[a-z]:\\(?:[^\s\\]+\\)*[^\s\\]+").unwrap(),
            Regex::new(r"(?i)\b(?:password|passwd|secret|token|api[_-]?key|authorization)\s*[:=]\s*[^\r\n]+").unwrap(),
            Regex::new(r"\b(?:\d{1,3}\.){3}\d{1,3}\b").unwrap(),
        ]
    })
}

fn clean(value: &str, max_bytes: usize) -> Result<String, StorageError> {
    if value.len() > max_bytes
        || value
            .chars()
            .any(|c| c.is_control() && c != '\n' && c != '\t')
    {
        return Err(StorageError::InvalidInput);
    }
    let mut result = value.trim().to_owned();
    for pattern in patterns() {
        result = pattern.replace_all(&result, "[скрыто]").to_string();
    }
    Ok(result)
}

pub fn preview(draft: FeedbackDraft) -> Result<FeedbackPreview, StorageError> {
    let summary = clean(&draft.summary, 120)?;
    let description = clean(&draft.description, 4000)?;
    if summary.is_empty() || description.is_empty() {
        return Err(StorageError::InvalidInput);
    }
    let attachment = draft
        .attachment
        .as_ref()
        .map(|file| {
            let name = file.name.trim();
            if name.len() > 80
                || name.is_empty()
                || !name.ends_with(".txt") && !name.ends_with(".log")
                || !name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_' || b == b'-')
                || name.contains("..")
            {
                return Err(StorageError::InvalidInput);
            }
            Ok(TextAttachment {
                name: name.into(),
                text: clean(&file.text, 12 * 1024)?,
            })
        })
        .transpose()?;
    let redacted = summary != draft.summary.trim()
        || description != draft.description.trim()
        || attachment
            .as_ref()
            .zip(draft.attachment.as_ref())
            .is_some_and(|(cleaned, original)| cleaned.text != original.text.trim());
    Ok(FeedbackPreview {
        draft: FeedbackDraft {
            summary,
            description,
            attachment,
        },
        redacted,
    })
}

fn directory(root: &Path, name: &str) -> Result<PathBuf, StorageError> {
    let path = root.join(name);
    fs::create_dir_all(&path)?;
    if fs::symlink_metadata(&path)?.file_type().is_symlink() {
        return Err(StorageError::Corrupt);
    }
    Ok(path)
}

fn report_path(root: &Path, id: &str) -> Result<PathBuf, StorageError> {
    if Uuid::parse_str(id).is_err() || id.len() != 36 {
        return Err(StorageError::InvalidInput);
    }
    Ok(directory(root, "feedback")?.join(format!("{id}.json")))
}

pub fn load(root: &Path, id: &str) -> Result<FeedbackReport, StorageError> {
    let path = report_path(root, id)?;
    if !fs::symlink_metadata(&path)?.file_type().is_file() {
        return Err(StorageError::Corrupt);
    }
    let file = File::open(path)?;
    if file.metadata()?.len() > MAX_FILE {
        return Err(StorageError::TooLarge);
    }
    let mut bytes = Vec::new();
    file.take(MAX_FILE + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_FILE {
        return Err(StorageError::TooLarge);
    }
    let report: FeedbackReport =
        serde_json::from_slice(&bytes).map_err(|_| StorageError::Corrupt)?;
    let checked = preview(FeedbackDraft {
        summary: report.summary.clone(),
        description: report.description.clone(),
        attachment: report.attachment.clone(),
    })?;
    if report.id != id || checked.redacted {
        return Err(StorageError::Corrupt);
    }
    Ok(report)
}

pub fn list(root: &Path) -> Result<Vec<FeedbackReport>, StorageError> {
    let directory = directory(root, "feedback")?;
    let mut reports = Vec::new();
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let name = entry.file_name();
        let Some(id) = name.to_str().and_then(|name| name.strip_suffix(".json")) else {
            continue;
        };
        if Uuid::parse_str(id).is_ok() {
            reports.push(load(root, id)?);
        }
        if reports.len() > MAX_REPORTS {
            return Err(StorageError::TooLarge);
        }
    }
    reports.sort_by_key(|report| std::cmp::Reverse(report.created_at_unix_ms));
    Ok(reports)
}

/// A report is stored only after the user has seen the sanitized preview.
/// This API re-applies redaction even if a caller bypasses the frontend.
pub fn save(root: &Path, draft: FeedbackDraft) -> Result<FeedbackReport, StorageError> {
    if list(root)?.len() >= MAX_REPORTS {
        return Err(StorageError::TooLarge);
    }
    let draft = preview(draft)?.draft;
    let report = FeedbackReport {
        id: Uuid::new_v4().to_string(),
        created_at_unix_ms: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64,
        summary: draft.summary,
        description: draft.description,
        attachment: draft.attachment,
    };
    let bytes = serde_json::to_vec(&report).map_err(|_| StorageError::InvalidInput)?;
    if bytes.len() as u64 > MAX_FILE {
        return Err(StorageError::TooLarge);
    }
    let destination = report_path(root, &report.id)?;
    let pending = destination.with_extension("pending");
    let write = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&pending)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&pending, &destination)
    })();
    if write.is_err() {
        let _ = fs::remove_file(pending);
    }
    write?;
    Ok(report)
}

/// Exports only the already sanitized report to a predictable user-local
/// folder. No network request, arbitrary destination or directory traversal.
pub fn export(root: &Path, id: &str) -> Result<PathBuf, StorageError> {
    let report = load(root, id)?;
    let destination = directory(root, "exports")?.join(format!("ilsta-feedback-{id}.json"));
    let data = serde_json::to_vec_pretty(&report).map_err(|_| StorageError::Corrupt)?;
    match OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&destination)
    {
        Ok(mut file) => {
            file.write_all(&data)?;
            file.sync_all()?;
        }
        Err(e)
            if e.kind() == std::io::ErrorKind::AlreadyExists
                && fs::symlink_metadata(&destination)?.file_type().is_file()
                && fs::read(&destination)? == data => {}
        Err(e) => return Err(e.into()),
    }
    Ok(destination)
}

/// Delete a local draft after validating its identifier and contents. An
/// exported copy is a separate user-owned file and remains untouched.
pub fn delete(root: &Path, id: &str) -> Result<(), StorageError> {
    load(root, id)?;
    fs::remove_file(report_path(root, id)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_secrets_before_local_save_and_export_and_refuses_traversal() {
        let root = std::env::temp_dir().join(format!("ilsta-feedback-{}", Uuid::new_v4()));
        let draft = FeedbackDraft {
            summary: "Error at C:\\Users\\alice\\notes.txt".into(),
            description: "alice@example.org on 192.168.1.1\nAuthorization: Bearer abcd1234".into(),
            attachment: Some(TextAttachment {
                name: "trace.log".into(),
                text: "password:topsecret".into(),
            }),
        };
        let first = preview(draft.clone()).unwrap();
        assert!(first.redacted);
        assert!(!first.draft.description.contains("alice@"));
        let saved = save(&root, draft).unwrap();
        assert_eq!(list(&root).unwrap().len(), 1);
        let exported = export(&root, &saved.id).unwrap();
        let bytes = fs::read(exported).unwrap();
        for secret in [
            "alice@",
            "abcd1234",
            "topsecret",
            "192.168.1.1",
            "notes.txt",
        ] {
            assert!(!String::from_utf8_lossy(&bytes).contains(secret));
        }
        assert!(load(&root, "../state.json").is_err());
        assert!(save(
            &root,
            FeedbackDraft {
                attachment: Some(TextAttachment {
                    name: "../private.txt".into(),
                    text: "x".into()
                }),
                ..first.draft
            }
        )
        .is_err());
        delete(&root, &saved.id).unwrap();
        assert!(list(&root).unwrap().is_empty());
        assert!(delete(&root, &saved.id).is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
