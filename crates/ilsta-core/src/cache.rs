//! Bounded offline cache for metadata whose digest has already been checked
//! against an independently trusted manifest. A hash alone is not a signature.
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::storage::StorageError;

const MAX_ITEMS: usize = 64;
const MAX_DOCUMENT: usize = 48 * 1024;
const MAX_FILE: u64 = 64 * 1024;

fn hash(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CacheRecord {
    pub source: String,
    pub locale: String,
    pub compatibility: String,
    pub fetched_at_unix_ms: u64,
    pub valid_until_unix_ms: u64,
    pub expected_sha256: String,
    pub content: String,
}

impl CacheRecord {
    fn validate(&self) -> Result<(), StorageError> {
        if self.content.len() > MAX_DOCUMENT
            || self.content.is_empty()
            || self.valid_until_unix_ms <= self.fetched_at_unix_ms
            || self.valid_until_unix_ms - self.fetched_at_unix_ms > 30 * 24 * 60 * 60 * 1000
            || self.expected_sha256.len() != 64
            || !self.expected_sha256.bytes().all(|b| b.is_ascii_hexdigit())
            || !["ru", "en"].contains(&self.locale.as_str())
            || !valid_key(&self.source)
            || !valid_key(&self.compatibility)
        {
            return Err(StorageError::InvalidInput);
        }
        let actual = hash(self.content.as_bytes());
        if !actual.eq_ignore_ascii_case(&self.expected_sha256) {
            return Err(StorageError::Corrupt);
        }
        Ok(())
    }
}

fn valid_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= 64
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
        && !key.contains("..")
}

fn root_dir(root: &Path) -> Result<PathBuf, StorageError> {
    let path = root.join("cache");
    fs::create_dir_all(&path)?;
    if fs::symlink_metadata(&path)?.file_type().is_symlink() {
        return Err(StorageError::Corrupt);
    }
    Ok(path)
}

fn item_path(
    root: &Path,
    source: &str,
    locale: &str,
    compatibility: &str,
) -> Result<PathBuf, StorageError> {
    if !valid_key(source) || !valid_key(compatibility) || !["ru", "en"].contains(&locale) {
        return Err(StorageError::InvalidInput);
    }
    let key = format!("{source}:{locale}:{compatibility}");
    Ok(root_dir(root)?.join(format!("{}.json", hash(key.as_bytes()))))
}

/// Writes only when the caller provides an independently authenticated digest.
/// A future provider must verify the signed manifest before invoking this API.
pub fn put(root: &Path, item: CacheRecord) -> Result<(), StorageError> {
    item.validate()?;
    let path = item_path(root, &item.source, &item.locale, &item.compatibility)?;
    if path.exists() {
        return Err(StorageError::InvalidInput);
    }
    if fs::read_dir(root_dir(root)?)?.count() >= MAX_ITEMS {
        return Err(StorageError::TooLarge);
    }
    let bytes = serde_json::to_vec(&item).map_err(|_| StorageError::Corrupt)?;
    if bytes.len() as u64 > MAX_FILE {
        return Err(StorageError::TooLarge);
    }
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    Ok(())
}

/// Expired records are never returned as instructions or applied automatically.
pub fn get(
    root: &Path,
    source: &str,
    locale: &str,
    compatibility: &str,
    trusted_sha256: &str,
    now_ms: u64,
) -> Result<Option<CacheRecord>, StorageError> {
    if trusted_sha256.len() != 64 || !trusted_sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(StorageError::InvalidInput);
    }
    let path = item_path(root, source, locale, compatibility)?;
    let meta = match fs::symlink_metadata(&path) {
        Ok(meta) => meta,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    if !meta.file_type().is_file() || meta.len() > MAX_FILE {
        return Err(StorageError::Corrupt);
    }
    let mut bytes = Vec::new();
    File::open(path)?
        .take(MAX_FILE + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_FILE {
        return Err(StorageError::TooLarge);
    }
    let record: CacheRecord = serde_json::from_slice(&bytes).map_err(|_| StorageError::Corrupt)?;
    record.validate()?;
    if record.source != source
        || record.locale != locale
        || record.compatibility != compatibility
        || !record.expected_sha256.eq_ignore_ascii_case(trusted_sha256)
    {
        return Err(StorageError::Corrupt);
    }
    Ok((now_ms <= record.valid_until_unix_ms).then_some(record))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn offline_reads_only_untampered_fresh_scoped_content() {
        let root = std::env::temp_dir().join(format!("ilsta-cache-{}", uuid::Uuid::new_v4()));
        let text = "Only a signed manifest may supply the expected hash";
        let item = CacheRecord {
            source: "official-docs".into(),
            locale: "ru".into(),
            compatibility: "windows11".into(),
            fetched_at_unix_ms: 100,
            valid_until_unix_ms: 200,
            expected_sha256: hash(text.as_bytes()),
            content: text.into(),
        };
        let trusted = item.expected_sha256.clone();
        put(&root, item).unwrap();
        assert!(
            get(&root, "official-docs", "ru", "windows11", &trusted, 150)
                .unwrap()
                .is_some()
        );
        assert!(
            get(&root, "official-docs", "ru", "windows10", &trusted, 150)
                .unwrap()
                .is_none()
        );
        assert!(
            get(&root, "official-docs", "ru", "windows11", &trusted, 201)
                .unwrap()
                .is_none()
        );
        let path = item_path(&root, "official-docs", "ru", "windows11").unwrap();
        let content = fs::read_to_string(&path)
            .unwrap()
            .replace("Only a signed", "Only a forged");
        fs::write(path, content).unwrap();
        assert!(get(&root, "official-docs", "ru", "windows11", &trusted, 150).is_err());
        assert!(get(&root, "../private", "ru", "windows11", &trusted, 150).is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
