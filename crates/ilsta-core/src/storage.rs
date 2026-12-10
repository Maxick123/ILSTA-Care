//! Bounded offline state for a single user. The host chooses the per-user directory.
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const VERSION: u32 = 3;
const LIMIT: usize = 2 * 1024 * 1024;
const AUDIT_LIMIT: usize = 512;
const EVENT_LIMIT: usize = 512;
const OUTBOX_LIMIT: usize = 128;
const MAIN: &str = "state.json";
const BACKUP: &str = "state.backup.json";
const PENDING: &str = "state.pending.json";

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[derive(Debug)]
pub enum StorageError {
    Io(io::Error),
    Corrupt,
    UnsupportedVersion(u32),
    InvalidInput,
    TooLarge,
    Locked,
}
impl From<io::Error> for StorageError {
    fn from(value: io::Error) -> Self {
        Self::Io(value)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    System,
    Dark,
    Light,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Detail {
    #[default]
    Simple,
    Advanced,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PerformancePreference {
    #[default]
    Auto,
    Lite,
    Balanced,
    Performance,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UserPreferences {
    pub theme: Theme,
    pub detail: Detail,
    pub transparency: bool,
    pub animations: bool,
    pub scale_percent: u16,
    pub language: String,
    #[serde(default)]
    pub crash_collection: bool,
    #[serde(default)]
    pub performance_profile: PerformancePreference,
}
impl Default for UserPreferences {
    fn default() -> Self {
        Self {
            theme: Theme::System,
            detail: Detail::Simple,
            transparency: true,
            animations: true,
            scale_percent: 100,
            language: "ru".into(),
            crash_collection: false,
            performance_profile: PerformancePreference::Auto,
        }
    }
}
impl UserPreferences {
    pub fn validate(&self) -> Result<(), StorageError> {
        if !(75..=200).contains(&self.scale_percent)
            || !["ru", "en"].contains(&self.language.as_str())
        {
            return Err(StorageError::InvalidInput);
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AuditRecord {
    pub sequence: u64,
    pub action: String,
    pub outcome: String,
    #[serde(default)]
    pub occurred_at_unix_ms: u64,
}
impl AuditRecord {
    fn validate(&self) -> Result<(), StorageError> {
        let actions = [
            "read_status",
            "read_capabilities",
            "set_gaming_priority",
            "modify_system",
            "read_preferences",
            "write_preferences",
            "set_runtime_profile",
            "read_crash_reports",
            "delete_crash_report",
            "export_crash_report",
            "save_feedback",
            "delete_feedback",
            "export_feedback",
            "queue_feedback",
            "read_feedback",
        ];
        let outcomes = [
            "allowed",
            "denied",
            "confirmed",
            "confirmation_required",
            "confirmation_expired",
            "unsupported_privilege",
        ];
        if !actions.contains(&self.action.as_str()) || !outcomes.contains(&self.outcome.as_str()) {
            return Err(StorageError::InvalidInput);
        }
        Ok(())
    }
}

/// Only structural metadata is stored. Descriptions, secrets and dump bytes
/// belong in separately consented, redacted files, never in the event journal.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DurableEvent {
    pub event_id: String,
    pub kind: EventKind,
    pub occurred_at_unix_ms: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    PreferenceChanged,
    FeedbackApproved,
    CrashApproved,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OutboxEntry {
    pub event_id: String,
    pub kind: EventKind,
    pub attempts: u8,
}

fn valid_event_id(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(index, byte)| {
            if [8, 13, 18, 23].contains(&index) {
                byte == b'-'
            } else {
                byte.is_ascii_hexdigit()
            }
        })
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocalState {
    pub schema_version: u32,
    pub preferences: UserPreferences,
    pub audit: Vec<AuditRecord>,
    #[serde(default)]
    pub events: Vec<DurableEvent>,
    #[serde(default)]
    pub outbox: Vec<OutboxEntry>,
}
impl Default for LocalState {
    fn default() -> Self {
        Self {
            schema_version: VERSION,
            preferences: UserPreferences::default(),
            audit: vec![],
            events: vec![],
            outbox: vec![],
        }
    }
}
impl LocalState {
    fn validate(&self) -> Result<(), StorageError> {
        if self.schema_version != VERSION {
            return Err(StorageError::UnsupportedVersion(self.schema_version));
        }
        self.preferences.validate()?;
        if self.audit.len() > AUDIT_LIMIT {
            return Err(StorageError::TooLarge);
        }
        if self.events.len() > EVENT_LIMIT || self.outbox.len() > OUTBOX_LIMIT {
            return Err(StorageError::TooLarge);
        }
        for item in &self.audit {
            item.validate()?;
        }
        let mut event_ids = std::collections::HashSet::with_capacity(self.events.len());
        for event in &self.events {
            if !valid_event_id(&event.event_id) || !event_ids.insert(&event.event_id) {
                return Err(StorageError::InvalidInput);
            }
        }
        let mut pending_ids = std::collections::HashSet::with_capacity(self.outbox.len());
        for item in &self.outbox {
            if !valid_event_id(&item.event_id)
                || !pending_ids.insert(&item.event_id)
                || !matches!(
                    item.kind,
                    EventKind::FeedbackApproved | EventKind::CrashApproved
                )
                || item.attempts > 10
                || !self
                    .events
                    .iter()
                    .any(|e| e.event_id == item.event_id && e.kind == item.kind)
            {
                return Err(StorageError::InvalidInput);
            }
        }
        Ok(())
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    sha256: String,
    payload: String,
}

fn digest(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn encode(state: &LocalState) -> Result<Vec<u8>, StorageError> {
    state.validate()?;
    let payload = serde_json::to_string(state).map_err(|_| StorageError::Corrupt)?;
    let data = serde_json::to_vec(&Envelope {
        sha256: digest(payload.as_bytes()),
        payload,
    })
    .map_err(|_| StorageError::Corrupt)?;
    if data.len() > LIMIT {
        return Err(StorageError::TooLarge);
    }
    Ok(data)
}

fn decode(path: &Path) -> Result<(LocalState, bool), StorageError> {
    if fs::symlink_metadata(path)?.file_type().is_symlink() {
        return Err(StorageError::Corrupt);
    }
    let file = File::open(path)?;
    if file.metadata()?.len() > LIMIT as u64 {
        return Err(StorageError::TooLarge);
    }
    let mut bytes = vec![];
    file.take((LIMIT + 1) as u64).read_to_end(&mut bytes)?;
    if bytes.len() > LIMIT {
        return Err(StorageError::TooLarge);
    }
    let envelope: Envelope = serde_json::from_slice(&bytes).map_err(|_| StorageError::Corrupt)?;
    if envelope.sha256 != digest(envelope.payload.as_bytes()) {
        return Err(StorageError::Corrupt);
    }
    let header: serde_json::Value =
        serde_json::from_str(&envelope.payload).map_err(|_| StorageError::Corrupt)?;
    if let Some(version) = header
        .get("schema_version")
        .and_then(serde_json::Value::as_u64)
    {
        if version > u64::from(VERSION) {
            return Err(StorageError::UnsupportedVersion(
                u32::try_from(version).unwrap_or(u32::MAX),
            ));
        }
    }
    let mut state: LocalState =
        serde_json::from_str(&envelope.payload).map_err(|_| StorageError::Corrupt)?;
    // Schema 1 had no outbox; schema 2 had no crash consent. Missing consent
    // always defaults to off. Save migration with a backup before use.
    let migrated = (1..VERSION).contains(&state.schema_version);
    if migrated {
        state.schema_version = VERSION;
    }
    state.validate()?;
    Ok((state, migrated))
}

/// One writer per directory; no secrets, dumps, user text, or remote payloads accepted.
pub struct LocalStore {
    root: PathBuf,
    _lock: File,
    state: Mutex<LocalState>,
}
impl LocalStore {
    pub fn open(root: impl AsRef<Path>) -> Result<Self, StorageError> {
        fs::create_dir_all(root.as_ref())?;
        if fs::symlink_metadata(root.as_ref())?
            .file_type()
            .is_symlink()
        {
            return Err(StorageError::Corrupt);
        }
        let root = fs::canonicalize(root)?;
        let lock_path = root.join("state.lock");
        if fs::symlink_metadata(&lock_path).is_ok_and(|entry| entry.file_type().is_symlink()) {
            return Err(StorageError::Corrupt);
        }
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(lock_path)?;
        lock.try_lock().map_err(|_| StorageError::Locked)?;
        let main = root.join(MAIN);
        let backup = root.join(BACKUP);
        let (state, recovered, migrated) = match decode(&main) {
            Ok((value, migrated)) => (value, false, migrated),
            Err(StorageError::UnsupportedVersion(version)) => {
                return Err(StorageError::UnsupportedVersion(version))
            }
            Err(StorageError::Io(error)) if error.kind() == io::ErrorKind::NotFound => {
                match decode(&backup) {
                    Ok((value, migrated)) => (value, true, migrated),
                    Err(StorageError::Io(error)) if error.kind() == io::ErrorKind::NotFound => {
                        (LocalState::default(), false, false)
                    }
                    Err(error) => return Err(error),
                }
            }
            Err(error) => match decode(&backup) {
                Ok((value, migrated)) => (value, true, migrated),
                Err(_) => return Err(error),
            },
        };
        if recovered {
            if main.exists() {
                let quarantine = root.join("state.corrupt.json");
                if quarantine.exists() {
                    fs::remove_file(&quarantine)?;
                }
                fs::rename(&main, quarantine)?;
            }
            fs::copy(&backup, &main)?;
            OpenOptions::new().write(true).open(&main)?.sync_all()?;
        }
        let store = Self {
            root,
            _lock: lock,
            state: Mutex::new(state),
        };
        // Persist an upgrade or recovery through the ordinary checked writer.
        // For a fresh store, the first user change writes the initial snapshot.
        if recovered || migrated {
            store.update(|_| Ok(()))?;
        }
        Ok(store)
    }
    pub fn snapshot(&self) -> LocalState {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
    pub fn root(&self) -> &Path {
        &self.root
    }
    pub fn set_preferences(&self, preferences: UserPreferences) -> Result<(), StorageError> {
        preferences.validate()?;
        self.update(|state| {
            state.preferences = preferences;
            Ok(())
        })
    }
    /// Host calls this after PolicyEngine authorization; the preference and
    /// minimal audit entry are saved in the same snapshot.
    pub fn set_authorized_preferences(
        &self,
        preferences: UserPreferences,
    ) -> Result<(), StorageError> {
        preferences.validate()?;
        self.update(|state| {
            state.preferences = preferences;
            let sequence = state
                .audit
                .last()
                .map_or(1, |entry| entry.sequence.saturating_add(1));
            state.audit.push(AuditRecord {
                sequence,
                action: "write_preferences".into(),
                outcome: "allowed".into(),
                occurred_at_unix_ms: now_ms(),
            });
            if state.audit.len() > AUDIT_LIMIT {
                state.audit.remove(0);
            }
            Ok(())
        })
    }
    /// Scheduling changes have their own policy gate and durable audit entry.
    pub fn set_authorized_profile(
        &self,
        profile: PerformancePreference,
    ) -> Result<UserPreferences, StorageError> {
        self.update(|state| {
            state.preferences.performance_profile = profile;
            let sequence = state
                .audit
                .last()
                .map_or(1, |entry| entry.sequence.saturating_add(1));
            state.audit.push(AuditRecord {
                sequence,
                action: "set_runtime_profile".into(),
                outcome: "allowed".into(),
                occurred_at_unix_ms: now_ms(),
            });
            if state.audit.len() > AUDIT_LIMIT {
                state.audit.remove(0);
            }
            Ok(())
        })?;
        Ok(self.snapshot().preferences)
    }
    pub fn record_audit(&self, record: AuditRecord) -> Result<(), StorageError> {
        record.validate()?;
        self.update(|state| {
            if state
                .audit
                .iter()
                .any(|entry| entry.sequence == record.sequence)
            {
                return Ok(());
            }
            state.audit.push(record);
            if state.audit.len() > AUDIT_LIMIT {
                state.audit.remove(0);
            }
            Ok(())
        })
    }

    /// Persistent, rotated metadata journal; the allowlist excludes user data.
    pub fn record_local_action(&self, action: &str, outcome: &str) -> Result<(), StorageError> {
        let candidate = AuditRecord {
            sequence: 0,
            action: action.to_owned(),
            outcome: outcome.to_owned(),
            occurred_at_unix_ms: now_ms(),
        };
        candidate.validate()?;
        self.update(|state| {
            let sequence = state
                .audit
                .last()
                .map_or(1, |entry| entry.sequence.saturating_add(1));
            state.audit.push(AuditRecord {
                sequence,
                ..candidate
            });
            if state.audit.len() > AUDIT_LIMIT {
                state.audit.remove(0);
            }
            Ok(())
        })
    }

    /// Commits the event and delivery intent in one checksum-protected file.
    /// Enqueue is explicit: preference changes never cause a network request.
    pub fn append_event(&self, event: DurableEvent, enqueue: bool) -> Result<(), StorageError> {
        if !valid_event_id(&event.event_id)
            || (enqueue && event.kind == EventKind::PreferenceChanged)
        {
            return Err(StorageError::InvalidInput);
        }
        self.update(|state| {
            if state
                .events
                .iter()
                .any(|old| old.event_id == event.event_id)
            {
                return Err(StorageError::InvalidInput);
            }
            if enqueue {
                if state.outbox.len() == OUTBOX_LIMIT {
                    return Err(StorageError::TooLarge);
                }
                state.outbox.push(OutboxEntry {
                    event_id: event.event_id.clone(),
                    kind: event.kind,
                    attempts: 0,
                });
            }
            state.events.push(event);
            if state.events.len() > EVENT_LIMIT {
                // Never evict an event referenced by a pending delivery.
                if let Some(position) = state.events.iter().position(|old| {
                    !state
                        .outbox
                        .iter()
                        .any(|pending| pending.event_id == old.event_id)
                }) {
                    state.events.remove(position);
                } else {
                    return Err(StorageError::TooLarge);
                }
            }
            Ok(())
        })
    }

    /// A remote acknowledgement must be verified by the transport before
    /// calling this method. A failure leaves the event pending for a retry.
    pub fn acknowledge(&self, event_id: &str) -> Result<(), StorageError> {
        if !valid_event_id(event_id) {
            return Err(StorageError::InvalidInput);
        }
        self.update(|state| {
            state.outbox.retain(|entry| entry.event_id != event_id);
            Ok(())
        })
    }

    /// Withdraw a pending, unsent feedback approval before erasing the local
    /// report. Event and delivery intent disappear in the same snapshot.
    pub fn withdraw_feedback(&self, event_id: &str) -> Result<(), StorageError> {
        if !valid_event_id(event_id) {
            return Err(StorageError::InvalidInput);
        }
        self.update(|state| {
            if state.outbox.iter().any(|entry| {
                entry.event_id == event_id && entry.kind != EventKind::FeedbackApproved
            }) || state.events.iter().any(|event| {
                event.event_id == event_id && event.kind != EventKind::FeedbackApproved
            }) {
                return Err(StorageError::InvalidInput);
            }
            let pending = state.outbox.iter().any(|entry| entry.event_id == event_id);
            if pending {
                state.outbox.retain(|entry| entry.event_id != event_id);
                state.events.retain(|event| event.event_id != event_id);
            }
            Ok(())
        })
    }
    fn update(
        &self,
        mutate: impl FnOnce(&mut LocalState) -> Result<(), StorageError>,
    ) -> Result<(), StorageError> {
        let mut current = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let mut next = current.clone();
        mutate(&mut next)?;
        let data = encode(&next)?;
        let pending = self.root.join(PENDING);
        if pending.exists() {
            fs::remove_file(&pending)?;
        }
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&pending)?;
        file.write_all(&data)?;
        file.sync_all()?;
        drop(file);
        let main = self.root.join(MAIN);
        let backup = self.root.join(BACKUP);
        if main.exists() {
            if backup.exists() {
                fs::remove_file(&backup)?;
            }
            fs::rename(&main, &backup)?;
        }
        if let Err(error) = fs::rename(&pending, &main) {
            if backup.exists() && !main.exists() {
                let _ = fs::rename(&backup, &main);
            }
            return Err(StorageError::Io(error));
        }
        *current = next;
        Ok(())
    }
}

/// A separate crash watcher reads the consent bit without acquiring the
/// writer lock. A partial write or unreadable snapshot fails closed.
pub fn crash_collection_enabled(root: &Path) -> bool {
    crash_collection_consent(root).unwrap_or(false)
}

/// Distinguishes an explicit consent withdrawal from a temporarily unavailable
/// snapshot. Callers must not collect data when the snapshot cannot be read.
pub fn crash_collection_consent(root: &Path) -> Result<bool, StorageError> {
    decode(&root.join(MAIN)).map(|(state, _)| state.preferences.crash_collection)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(1);
    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let root = std::env::temp_dir().join(format!(
                "ilsta-storage-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&root).unwrap();
            Self(root)
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    #[test]
    fn profile_selection_survives_restart_and_old_snapshots_default_to_auto() {
        let fixture = Fixture::new();
        {
            let store = LocalStore::open(&fixture.0).unwrap();
            assert_eq!(
                store.snapshot().preferences.performance_profile,
                PerformancePreference::Auto
            );
            store
                .set_authorized_profile(PerformancePreference::Lite)
                .unwrap();
        }
        let store = LocalStore::open(&fixture.0).unwrap();
        assert_eq!(
            store.snapshot().preferences.performance_profile,
            PerformancePreference::Lite
        );
        assert!(store
            .snapshot()
            .audit
            .iter()
            .any(|entry| entry.action == "set_runtime_profile"));
        let mut legacy = serde_json::to_value(store.snapshot().preferences).unwrap();
        legacy
            .as_object_mut()
            .unwrap()
            .remove("performance_profile");
        let restored: UserPreferences = serde_json::from_value(legacy).unwrap();
        assert_eq!(restored.performance_profile, PerformancePreference::Auto);
    }

    #[test]
    fn writes_preferences_and_bounded_audit_across_restart() {
        let fixture = Fixture::new();
        {
            let store = LocalStore::open(&fixture.0).unwrap();
            let preferences = UserPreferences {
                theme: Theme::Light,
                ..Default::default()
            };
            store.set_preferences(preferences).unwrap();
            for sequence in 0..515 {
                store
                    .record_audit(AuditRecord {
                        sequence,
                        action: "read_status".into(),
                        outcome: "allowed".into(),
                        occurred_at_unix_ms: 0,
                    })
                    .unwrap();
            }
        }
        let store = LocalStore::open(&fixture.0).unwrap();
        assert_eq!(store.snapshot().preferences.theme, Theme::Light);
        assert_eq!(store.snapshot().audit.len(), AUDIT_LIMIT);
        assert_eq!(store.snapshot().audit[0].sequence, 3);
    }

    #[test]
    fn recovers_corrupt_primary_then_preserves_backup_on_next_update() {
        let fixture = Fixture::new();
        {
            let store = LocalStore::open(&fixture.0).unwrap();
            let preferences = UserPreferences {
                theme: Theme::Dark,
                ..Default::default()
            };
            store.set_preferences(preferences).unwrap();
            let preferences = UserPreferences {
                theme: Theme::Light,
                ..Default::default()
            };
            store.set_preferences(preferences).unwrap();
        }
        fs::write(fixture.0.join(MAIN), "corrupted").unwrap();
        {
            let store = LocalStore::open(&fixture.0).unwrap();
            assert_eq!(store.snapshot().preferences.theme, Theme::Dark);
            store.set_preferences(UserPreferences::default()).unwrap();
        }
        assert_eq!(
            LocalStore::open(&fixture.0)
                .unwrap()
                .snapshot()
                .preferences
                .theme,
            Theme::System
        );
    }

    #[test]
    fn second_writer_is_rejected_and_invalid_input_does_not_mutate() {
        let fixture = Fixture::new();
        let store = LocalStore::open(&fixture.0).unwrap();
        assert!(LocalStore::open(&fixture.0).is_err());
        let preferences = UserPreferences {
            scale_percent: 201,
            ..Default::default()
        };
        assert!(matches!(
            store.set_preferences(preferences),
            Err(StorageError::InvalidInput)
        ));
        assert!(matches!(
            store.record_audit(AuditRecord {
                sequence: 1,
                action: "secret from user".into(),
                outcome: "allowed".into(),
                occurred_at_unix_ms: 0,
            }),
            Err(StorageError::InvalidInput)
        ));
        assert_eq!(store.snapshot(), LocalState::default());
    }

    #[test]
    fn refuses_future_schema_even_with_older_backup() {
        let fixture = Fixture::new();
        {
            let store = LocalStore::open(&fixture.0).unwrap();
            store.set_preferences(UserPreferences::default()).unwrap();
            store.set_preferences(UserPreferences::default()).unwrap();
        }
        let future = LocalState {
            schema_version: VERSION + 1,
            ..LocalState::default()
        };
        let payload = serde_json::to_string(&future).unwrap();
        let data = serde_json::to_vec(&Envelope {
            sha256: digest(payload.as_bytes()),
            payload,
        })
        .unwrap();
        fs::write(fixture.0.join(MAIN), data).unwrap();
        assert!(matches!(
            LocalStore::open(&fixture.0),
            Err(StorageError::UnsupportedVersion(4))
        ));
        // Even a future snapshot with unknown fields must not be silently
        // replaced by the older backup.
        let payload = format!(
            "{{\"schema_version\":{},\"future_field\":true}}",
            VERSION + 1
        );
        let data = serde_json::to_vec(&Envelope {
            sha256: digest(payload.as_bytes()),
            payload,
        })
        .unwrap();
        fs::write(fixture.0.join(MAIN), data).unwrap();
        assert!(matches!(
            LocalStore::open(&fixture.0),
            Err(StorageError::UnsupportedVersion(4))
        ));
    }

    #[test]
    fn migrates_v1_without_losing_preferences_and_keeps_old_backup() {
        let fixture = Fixture::new();
        let mut preferences = serde_json::to_value(UserPreferences {
            theme: Theme::Light,
            ..Default::default()
        })
        .unwrap();
        preferences
            .as_object_mut()
            .unwrap()
            .remove("crash_collection");
        let old = serde_json::json!({
            "schema_version": 1,
            "preferences": preferences,
            "audit": []
        });
        let payload = serde_json::to_string(&old).unwrap();
        let data = serde_json::to_vec(&Envelope {
            sha256: digest(payload.as_bytes()),
            payload,
        })
        .unwrap();
        fs::write(fixture.0.join(MAIN), data).unwrap();
        {
            let store = LocalStore::open(&fixture.0).unwrap();
            assert_eq!(store.snapshot().schema_version, VERSION);
            assert_eq!(store.snapshot().preferences.theme, Theme::Light);
            assert!(!store.snapshot().preferences.crash_collection);
        }
        assert_eq!(
            decode(&fixture.0.join(MAIN)).unwrap().0.schema_version,
            VERSION
        );
        assert!(fixture.0.join(BACKUP).exists());
    }

    #[test]
    fn migrates_v2_with_consent_disabled_when_field_is_absent() {
        let fixture = Fixture::new();
        let mut preferences = serde_json::to_value(UserPreferences::default()).unwrap();
        preferences
            .as_object_mut()
            .unwrap()
            .remove("crash_collection");
        let previous = serde_json::json!({
            "schema_version": 2, "preferences": preferences, "audit": [],
            "events": [], "outbox": []
        });
        let payload = serde_json::to_string(&previous).unwrap();
        fs::write(
            fixture.0.join(MAIN),
            serde_json::to_vec(&Envelope {
                sha256: digest(payload.as_bytes()),
                payload,
            })
            .unwrap(),
        )
        .unwrap();
        let store = LocalStore::open(&fixture.0).unwrap();
        assert_eq!(store.snapshot().schema_version, VERSION);
        assert!(!store.snapshot().preferences.crash_collection);
        assert!(!crash_collection_enabled(&fixture.0));
        assert!(fixture.0.join(BACKUP).exists());
    }

    #[test]
    fn event_and_delivery_intent_survive_restart_and_ack() {
        let fixture = Fixture::new();
        let id = "aa000000-0000-0000-0000-000000000001";
        let event = DurableEvent {
            event_id: id.into(),
            kind: EventKind::FeedbackApproved,
            occurred_at_unix_ms: 10,
        };
        {
            let store = LocalStore::open(&fixture.0).unwrap();
            store.append_event(event.clone(), true).unwrap();
            assert!(matches!(
                store.append_event(event, true),
                Err(StorageError::InvalidInput)
            ));
        }
        {
            let store = LocalStore::open(&fixture.0).unwrap();
            assert_eq!(store.snapshot().outbox.len(), 1);
            assert_eq!(store.snapshot().outbox[0].event_id, id);
            store.acknowledge(id).unwrap();
        }
        assert!(LocalStore::open(&fixture.0)
            .unwrap()
            .snapshot()
            .outbox
            .is_empty());
    }

    #[test]
    fn withdrawing_feedback_removes_only_its_pending_delivery_across_restart() {
        let fixture = Fixture::new();
        let id = "aa000000-0000-0000-0000-000000000001";
        {
            let store = LocalStore::open(&fixture.0).unwrap();
            store
                .append_event(
                    DurableEvent {
                        event_id: id.into(),
                        kind: EventKind::FeedbackApproved,
                        occurred_at_unix_ms: 10,
                    },
                    true,
                )
                .unwrap();
            store.withdraw_feedback(id).unwrap();
        }
        let store = LocalStore::open(&fixture.0).unwrap();
        assert!(store.snapshot().outbox.is_empty());
        assert!(store.snapshot().events.is_empty());
    }

    #[test]
    fn withdrawal_preserves_history_after_delivery_acknowledgement() {
        let fixture = Fixture::new();
        let store = LocalStore::open(&fixture.0).unwrap();
        let id = "aa000000-0000-0000-0000-000000000002";
        store
            .append_event(
                DurableEvent {
                    event_id: id.into(),
                    kind: EventKind::FeedbackApproved,
                    occurred_at_unix_ms: 10,
                },
                true,
            )
            .unwrap();
        store.acknowledge(id).unwrap();
        store.withdraw_feedback(id).unwrap();
        assert_eq!(store.snapshot().events.len(), 1);
    }

    #[test]
    fn blocked_pending_file_leaves_previous_snapshot_untouched() {
        let fixture = Fixture::new();
        let store = LocalStore::open(&fixture.0).unwrap();
        let before = store.snapshot();
        fs::create_dir(fixture.0.join(PENDING)).unwrap();
        assert!(store
            .set_preferences(UserPreferences {
                theme: Theme::Dark,
                ..Default::default()
            })
            .is_err());
        assert_eq!(store.snapshot(), before);
        fs::remove_dir(fixture.0.join(PENDING)).unwrap();
    }

    #[test]
    fn interrupted_replace_recovers_last_committed_snapshot() {
        let fixture = Fixture::new();
        {
            let store = LocalStore::open(&fixture.0).unwrap();
            store
                .set_preferences(UserPreferences {
                    theme: Theme::Dark,
                    ..Default::default()
                })
                .unwrap();
        }
        // Model a power loss between moving the primary to the backup and
        // promoting the fully written pending snapshot. The pending file is
        // intentionally ignored: it was not yet committed by rename.
        fs::write(
            fixture.0.join(PENDING),
            encode(&LocalState::default()).unwrap(),
        )
        .unwrap();
        fs::rename(fixture.0.join(MAIN), fixture.0.join(BACKUP)).unwrap();
        {
            let store = LocalStore::open(&fixture.0).unwrap();
            assert_eq!(store.snapshot().preferences.theme, Theme::Dark);
            assert!(!fixture.0.join(PENDING).exists());
        }
        assert_eq!(
            LocalStore::open(&fixture.0)
                .unwrap()
                .snapshot()
                .preferences
                .theme,
            Theme::Dark
        );
    }

    #[test]
    fn full_outbox_rejects_new_delivery_without_discarding_old_entries() {
        let fixture = Fixture::new();
        let store = LocalStore::open(&fixture.0).unwrap();
        let event = |number| DurableEvent {
            event_id: format!("00000000-0000-0000-0000-{number:012x}"),
            kind: EventKind::FeedbackApproved,
            occurred_at_unix_ms: 10,
        };
        for number in 0..OUTBOX_LIMIT {
            store.append_event(event(number), true).unwrap();
        }
        let before = store.snapshot();
        assert!(matches!(
            store.append_event(event(OUTBOX_LIMIT), true),
            Err(StorageError::TooLarge)
        ));
        assert_eq!(store.snapshot(), before);
        store.acknowledge(&event(0).event_id).unwrap();
        store.append_event(event(OUTBOX_LIMIT), true).unwrap();
        assert_eq!(store.snapshot().outbox.len(), OUTBOX_LIMIT);
    }
}
