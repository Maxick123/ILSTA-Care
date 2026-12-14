//! Bounded offline cache for metadata whose digest has already been checked
//! against an independently trusted manifest. A hash alone is not a signature.
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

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
/// Refresh replaces the same key; new keys reclaim expired, validated records.
/// A full cache of fresh entries returns TooLarge. Contending writers return Locked.
pub fn put(root: &Path, item: CacheRecord) -> Result<(), StorageError> {
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    put_at(root, item, now_ms)
}

fn put_at(root: &Path, item: CacheRecord, now_ms: u64) -> Result<(), StorageError> {
    item.validate()?;
    let path = item_path(root, &item.source, &item.locale, &item.compatibility)?;
    let bytes = serde_json::to_vec(&item).map_err(|_| StorageError::Corrupt)?;
    if bytes.len() as u64 > MAX_FILE {
        return Err(StorageError::TooLarge);
    }
    let directory = root_dir(root)?;
    let lock_path = directory.join("cache.lock");
    if fs::symlink_metadata(&lock_path).is_ok_and(|meta| !meta.file_type().is_file()) {
        return Err(StorageError::Corrupt);
    }
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(lock_path)?;
    lock.try_lock().map_err(|_| StorageError::Locked)?;
    let replacing = match fs::symlink_metadata(&path) {
        Ok(meta) if meta.file_type().is_file() => true,
        Ok(_) => return Err(StorageError::Corrupt),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => false,
        Err(error) => return Err(error.into()),
    };
    if !replacing {
        let mut count = 0;
        for entry in fs::read_dir(&directory)? {
            let entry = entry?;
            let name = entry.file_name();
            let Some(stem) = name.to_str().and_then(|name| name.strip_suffix(".json")) else {
                continue;
            };
            if stem.len() != 64 || !stem.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                continue;
            }
            // Only a valid record whose key matches its filename belongs to this cache.
            // Unrecognized files are retained, including malformed cache candidates.
            let expired = read_record(&entry.path()).is_ok_and(|record| {
                now_ms > record.valid_until_unix_ms
                    && hash(
                        format!(
                            "{}:{}:{}",
                            record.source, record.locale, record.compatibility
                        )
                        .as_bytes(),
                    ) == stem
            });
            if expired {
                fs::remove_file(entry.path())?;
            } else {
                count += 1;
            }
        }
        if count >= MAX_ITEMS {
            return Err(StorageError::TooLarge);
        }
    }
    let pending = directory.join(format!(".cache-pending-{}", uuid::Uuid::new_v4()));
    replace_record(&path, &pending, &bytes)
}

fn replace_record(path: &Path, pending: &Path, bytes: &[u8]) -> Result<(), StorageError> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(pending)?;
    struct Pending<'a>(&'a Path);
    impl Drop for Pending<'_> {
        fn drop(&mut self) {
            let _ = fs::remove_file(self.0);
        }
    }
    let _cleanup = Pending(pending);
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    // Same-directory rename replaces the old regular file atomically on Windows
    // and Unix. Never remove the last readable target before promotion succeeds.
    fs::rename(pending, path)?;
    Ok(())
}

fn read_record(path: &Path) -> Result<CacheRecord, StorageError> {
    let meta = fs::symlink_metadata(path)?;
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
    Ok(record)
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
    let record = match read_record(&path) {
        Ok(record) => record,
        Err(StorageError::Io(e)) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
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

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            Self(std::env::temp_dir().join(format!("ilsta-cache-{}", uuid::Uuid::new_v4())))
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn record(source: &str, text: &str) -> CacheRecord {
        CacheRecord {
            source: source.into(),
            locale: "ru".into(),
            compatibility: "windows11".into(),
            fetched_at_unix_ms: 100,
            valid_until_unix_ms: 200,
            expected_sha256: hash(text.as_bytes()),
            content: text.into(),
        }
    }

    #[test]
    fn refreshes_full_cache_atomically_and_preserves_target_on_rejected_input_or_pending_failure() {
        let fixture = Fixture::new();
        for number in 0..MAX_ITEMS {
            put_at(&fixture.0, record(&format!("source-{number}"), "old"), 150).unwrap();
        }
        let path = item_path(&fixture.0, "source-0", "ru", "windows11").unwrap();
        put_at(&fixture.0, record("source-0", "refreshed"), 150).unwrap();
        let before = fs::read(&path).unwrap();
        let mut invalid = record("source-0", "invalid");
        invalid.expected_sha256 = hash(b"wrong");
        assert!(put_at(&fixture.0, invalid, 150).is_err());
        assert_eq!(fs::read(&path).unwrap(), before);
        let pending = fixture.0.join("cache").join("blocked-pending");
        fs::create_dir(&pending).unwrap();
        assert!(replace_record(&path, &pending, b"never written").is_err());
        assert_eq!(fs::read(&path).unwrap(), before);
        assert!(pending.is_dir());
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            // Deny delete sharing to force the actual Windows rename to fail.
            let held = OpenOptions::new()
                .read(true)
                .share_mode(0)
                .open(&path)
                .unwrap();
            assert!(put_at(&fixture.0, record("source-0", "cannot promote"), 150).is_err());
            drop(held);
            assert_eq!(fs::read(&path).unwrap(), before);
            assert!(fs::read_dir(root_dir(&fixture.0).unwrap())
                .unwrap()
                .all(|entry| {
                    !entry
                        .unwrap()
                        .file_name()
                        .to_string_lossy()
                        .starts_with(".cache-pending-")
                }));
        }
        assert_eq!(
            get(
                &fixture.0,
                "source-0",
                "ru",
                "windows11",
                &hash(b"refreshed"),
                150
            )
            .unwrap()
            .unwrap()
            .content,
            "refreshed"
        );
        assert!(matches!(
            put_at(&fixture.0, record("new-source", "fresh"), 200),
            Err(StorageError::TooLarge)
        ));
    }

    #[test]
    fn expires_only_owned_records_and_preserves_unrelated_files() {
        let fixture = Fixture::new();
        for number in 0..MAX_ITEMS {
            put_at(&fixture.0, record(&format!("source-{number}"), "old"), 150).unwrap();
        }
        let directory = root_dir(&fixture.0).unwrap();
        let unrelated = directory.join("notes.txt");
        fs::write(&unrelated, b"keep user data").unwrap();
        // Even valid expired JSON is not owned unless its key hashes to the filename.
        let mismatched = directory.join(format!("{}.json", "f".repeat(64)));
        let original = serde_json::to_vec(&record("different-key", "keep record")).unwrap();
        fs::write(&mismatched, &original).unwrap();
        put_at(&fixture.0, record("new-source", "fresh"), 201).unwrap();
        assert_eq!(fs::read(unrelated).unwrap(), b"keep user data");
        assert_eq!(fs::read(mismatched).unwrap(), original);
        for number in 0..MAX_ITEMS {
            assert!(
                !item_path(&fixture.0, &format!("source-{number}"), "ru", "windows11")
                    .unwrap()
                    .exists()
            );
        }
        assert!(item_path(&fixture.0, "new-source", "ru", "windows11")
            .unwrap()
            .exists());
    }

    #[test]
    fn competing_writers_cannot_exceed_capacity_or_overwrite_a_locked_cache() {
        let fixture = Fixture::new();
        for number in 0..MAX_ITEMS - 1 {
            put_at(&fixture.0, record(&format!("source-{number}"), "old"), 150).unwrap();
        }
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .open(root_dir(&fixture.0).unwrap().join("cache.lock"))
            .unwrap();
        lock.try_lock().unwrap();
        assert!(matches!(
            put_at(&fixture.0, record("blocked", "fresh"), 150),
            Err(StorageError::Locked)
        ));
        drop(lock);
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(8));
        let mut writers = vec![];
        for number in 0..8 {
            let root = fixture.0.clone();
            let barrier = barrier.clone();
            writers.push(std::thread::spawn(move || {
                barrier.wait();
                put_at(&root, record(&format!("concurrent-{number}"), "fresh"), 150)
            }));
        }
        let mut successes = 0;
        for writer in writers {
            match writer.join().unwrap() {
                Ok(()) => successes += 1,
                Err(StorageError::Locked | StorageError::TooLarge) => {}
                Err(error) => panic!("unexpected writer error: {error:?}"),
            }
        }
        assert_eq!(successes, 1);
        assert_eq!(
            fs::read_dir(root_dir(&fixture.0).unwrap())
                .unwrap()
                .filter(|entry| entry
                    .as_ref()
                    .unwrap()
                    .path()
                    .extension()
                    .is_some_and(|ext| ext == "json"))
                .count(),
            MAX_ITEMS
        );
    }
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
