//! A second instance of the packaged EXE watches the desktop process without
//! loading Tauri. Collection is opt-in and remains entirely on this PC.
use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::path::Path;
use std::process::{Child, Command};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(any(windows, test))]
use ilsta_core::storage::crash_collection_consent;
use ilsta_core::storage::crash_collection_enabled;
use serde::{Deserialize, Serialize};

const MAX_REPORTS: usize = 16;

pub struct CrashWatchState {
    child: Mutex<Option<Child>>,
    pub write_lock: Mutex<()>,
}
impl Default for CrashWatchState {
    fn default() -> Self {
        Self {
            child: Mutex::new(None),
            write_lock: Mutex::new(()),
        }
    }
}

#[derive(Serialize, Deserialize)]
struct CrashCode {
    schema_version: u32,
    application_version: String,
    exit_code_hex: String,
    observed_at_unix_ms: u64,
}

fn record(root: &Path, pid: u32, start_id: u128, exit_code: u32) -> io::Result<()> {
    if exit_code == 0 || !crash_collection_enabled(root) {
        return Ok(());
    }
    let spool = root.join("crash-reports");
    fs::create_dir_all(&spool)?;
    if fs::symlink_metadata(&spool)?.file_type().is_symlink() {
        return Err(io::Error::other("Invalid crash report directory"));
    }
    let data = serde_json::to_vec(&CrashCode {
        schema_version: 1,
        application_version: env!("CARGO_PKG_VERSION").into(),
        exit_code_hex: format!("{exit_code:08X}"),
        observed_at_unix_ms: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64,
    })
    .map_err(io::Error::other)?;
    let filename = spool.join(format!("report-{start_id}-{pid}.json"));
    let mut file = match OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(filename)
    {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => return Ok(()),
        Err(error) => return Err(error),
    };
    file.write_all(&data)?;
    file.sync_all()?;
    let mut reports: Vec<_> = fs::read_dir(&spool)?
        .flatten()
        .filter(|entry| {
            entry.file_name().to_string_lossy().starts_with("report-")
                && entry.path().extension().is_some_and(|ext| ext == "json")
                && entry.file_type().is_ok_and(|kind| kind.is_file())
        })
        .collect();
    reports.sort_by_key(|entry| entry.file_name());
    let excess = reports.len().saturating_sub(MAX_REPORTS);
    for entry in reports.into_iter().take(excess) {
        let _ = fs::remove_file(entry.path());
    }
    Ok(())
}

#[derive(Serialize)]
pub struct CrashEntry {
    pub id: String,
    pub application_version: String,
    pub exit_code_hex: String,
    pub observed_at_unix_ms: u64,
}

fn safe_name(id: &str) -> bool {
    let Some(core) = id
        .strip_prefix("report-")
        .and_then(|part| part.strip_suffix(".json"))
    else {
        return false;
    };
    let mut parts = core.split('-');
    parts
        .next()
        .is_some_and(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
        && parts
            .next()
            .is_some_and(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
        && parts.next().is_none()
}

pub fn list(root: &Path) -> io::Result<Vec<CrashEntry>> {
    let spool = root.join("crash-reports");
    if !spool.exists() {
        return Ok(vec![]);
    }
    if fs::symlink_metadata(&spool)?.file_type().is_symlink() {
        return Err(io::Error::other("Invalid spool"));
    }
    let mut reports = vec![];
    for entry in fs::read_dir(spool)? {
        let entry = entry?;
        let id = entry.file_name().to_string_lossy().to_string();
        if !safe_name(&id) || !entry.file_type()?.is_file() {
            continue;
        }
        let file = fs::File::open(entry.path())?;
        if file.metadata()?.len() > 512 {
            continue;
        }
        let mut bytes = vec![];
        file.take(513).read_to_end(&mut bytes)?;
        let Ok(report) = serde_json::from_slice::<CrashCode>(&bytes) else {
            continue;
        };
        if report.schema_version != 1
            || report.application_version.len() > 32
            || !report
                .application_version
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
            || report.exit_code_hex.len() != 8
            || !report
                .exit_code_hex
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit())
        {
            continue;
        }
        reports.push(CrashEntry {
            id,
            application_version: report.application_version,
            exit_code_hex: report.exit_code_hex,
            observed_at_unix_ms: report.observed_at_unix_ms,
        });
    }
    reports.sort_by(|a, b| b.id.cmp(&a.id));
    reports.truncate(MAX_REPORTS);
    Ok(reports)
}

pub fn delete(root: &Path, id: &str) -> io::Result<()> {
    if !safe_name(id) {
        return Err(io::Error::other("Invalid report identifier"));
    }
    let spool = root.join("crash-reports");
    if fs::symlink_metadata(&spool)?.file_type().is_symlink() {
        return Err(io::Error::other("Invalid spool"));
    }
    let path = spool.join(id);
    if !fs::symlink_metadata(&path)?.file_type().is_file() {
        return Err(io::Error::other("Invalid report"));
    }
    fs::remove_file(path)
}

/// A separate local export is created only after an explicit user action.
pub fn export(root: &Path, id: &str) -> io::Result<std::path::PathBuf> {
    if !safe_name(id) {
        return Err(io::Error::other("Invalid report identifier"));
    }
    let report = list(root)?
        .into_iter()
        .find(|report| report.id == id)
        .ok_or_else(|| io::Error::other("Report unavailable"))?;
    let exports = root.join("exports");
    fs::create_dir_all(&exports)?;
    if fs::symlink_metadata(&exports)?.file_type().is_symlink() {
        return Err(io::Error::other("Invalid export directory"));
    }
    let path = exports.join(format!("ilsta-crash-{id}"));
    let bytes = serde_json::to_vec_pretty(&report).map_err(io::Error::other)?;
    match OpenOptions::new().create_new(true).write(true).open(&path) {
        Ok(mut file) => {
            file.write_all(&bytes)?;
            file.sync_all()?;
        }
        Err(e)
            if e.kind() == io::ErrorKind::AlreadyExists
                && fs::symlink_metadata(&path)?.file_type().is_file()
                && fs::read(&path)? == bytes => {}
        Err(e) => return Err(e),
    }
    Ok(path)
}

pub fn enable(state: &CrashWatchState, root: &Path) -> io::Result<()> {
    let mut child = state.child.lock().unwrap_or_else(|e| e.into_inner());
    if child
        .as_mut()
        .is_some_and(|process| process.try_wait().is_ok_and(|status| status.is_none()))
    {
        return Ok(());
    }
    if !crash_collection_enabled(root) {
        return Err(io::Error::other("Consent is unavailable"));
    }
    let local = fs::canonicalize(
        std::env::var_os("LOCALAPPDATA")
            .ok_or_else(|| io::Error::other("No user data directory"))?,
    )?;
    if !fs::canonicalize(root)?.starts_with(local) {
        return Err(io::Error::other("Invalid user data directory"));
    }
    let start_id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let mut command = Command::new(std::env::current_exe()?);
    command
        .arg("--ilsta-crash-watch")
        .arg(std::process::id().to_string())
        .arg(start_id.to_string())
        .arg(root);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    *child = Some(command.spawn()?);
    Ok(())
}

pub fn disable(state: &CrashWatchState) {
    let mut child = state.child.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(mut process) = child.take() {
        let _ = process.kill();
        let _ = process.wait();
    }
}

pub fn maybe_watch_from_args() -> bool {
    let mut args = std::env::args_os();
    let _ = args.next();
    if args.next().is_none_or(|arg| arg != "--ilsta-crash-watch") {
        return false;
    }
    let parsed = (|| {
        let pid: u32 = args.next()?.to_str()?.parse().ok()?;
        let start_id: u128 = args.next()?.to_str()?.parse().ok()?;
        let root = std::path::PathBuf::from(args.next()?);
        if args.next().is_some() {
            return None;
        }
        let local = fs::canonicalize(std::env::var_os("LOCALAPPDATA")?).ok()?;
        let root = fs::canonicalize(root).ok()?;
        if !root.starts_with(local) {
            return None;
        }
        Some((pid, start_id, root))
    })();
    if let Some((pid, start_id, root)) = parsed {
        watch(pid, start_id, &root);
    }
    true
}

#[cfg(windows)]
fn watch(pid: u32, start_id: u128, root: &Path) {
    use std::ffi::c_void;
    #[link(name = "kernel32")]
    extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
        fn WaitForSingleObject(handle: *mut c_void, milliseconds: u32) -> u32;
        fn GetExitCodeProcess(handle: *mut c_void, code: *mut u32) -> i32;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }
    // SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION. A bounded wait avoids
    // a busy loop and checks consent again immediately before writing.
    let handle = unsafe { OpenProcess(0x0010_1000, 0, pid) };
    if handle.is_null() {
        return;
    }
    loop {
        if consent_withdrawn(root) {
            break;
        }
        match unsafe { WaitForSingleObject(handle, 1000) } {
            0 => {
                let mut code = 0;
                if unsafe { GetExitCodeProcess(handle, &mut code) } != 0 {
                    let _ = record(root, pid, start_id, code);
                }
                break;
            }
            0x102 => {}
            _ => break,
        }
    }
    unsafe {
        CloseHandle(handle);
    }
}

// Atomic snapshot replacement briefly leaves the primary absent. Keep the
// watcher alive in that case, but record() still requires readable opt-in.
#[cfg(any(windows, test))]
fn consent_withdrawn(root: &Path) -> bool {
    matches!(crash_collection_consent(root), Ok(false))
}

#[cfg(not(windows))]
fn watch(_pid: u32, _start_id: u128, _root: &Path) {}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transient_snapshot_gap_keeps_watcher_alive_without_collecting() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("ilsta-crash-gap-{unique}"));
        let store = ilsta_core::storage::LocalStore::open(&root).unwrap();
        let mut prefs = store.snapshot().preferences;
        prefs.crash_collection = true;
        store.set_preferences(prefs.clone()).unwrap();
        assert!(!consent_withdrawn(&root));
        // Reproduce the interval between main -> backup and pending -> main.
        fs::rename(root.join("state.json"), root.join("state.backup.json")).unwrap();
        assert!(!consent_withdrawn(&root));
        record(&root, 10, 1, 0xC0000005).unwrap();
        assert!(!root.join("crash-reports").exists());
        fs::rename(root.join("state.backup.json"), root.join("state.json")).unwrap();
        record(&root, 10, 2, 0xC0000005).unwrap();
        assert_eq!(list(&root).unwrap().len(), 1);
        prefs.crash_collection = false;
        store.set_preferences(prefs).unwrap();
        assert!(consent_withdrawn(&root));
        record(&root, 10, 3, 0xC0000005).unwrap();
        assert_eq!(list(&root).unwrap().len(), 1);
        drop(store);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn records_only_with_consent_and_rotates_minimal_reports() {
        let root = std::env::temp_dir().join(format!("ilsta-crash-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let store = ilsta_core::storage::LocalStore::open(&root).unwrap();
        record(&root, 10, 0, 0xC0000005).unwrap();
        assert!(!root.join("crash-reports").exists());
        let mut prefs = store.snapshot().preferences;
        prefs.crash_collection = true;
        store.set_preferences(prefs).unwrap();
        record(&root, 10, 0, 0).unwrap();
        for id in 0..20 {
            record(&root, 10, id, 0xC0000005).unwrap();
        }
        let files = fs::read_dir(root.join("crash-reports"))
            .unwrap()
            .collect::<Vec<_>>();
        assert_eq!(files.len(), MAX_REPORTS);
        let text = fs::read_to_string(files[0].as_ref().unwrap().path()).unwrap();
        assert!(text.contains("C0000005"));
        assert!(!text.contains("LOCALAPPDATA"));
        let reports = list(&root).unwrap();
        assert_eq!(reports.len(), MAX_REPORTS);
        let exported = export(&root, &reports[0].id).unwrap();
        assert!(exported.exists());
        assert!(export(&root, "../state.json").is_err());
        assert!(delete(&root, "../state.json").is_err());
        delete(&root, &reports[0].id).unwrap();
        assert_eq!(list(&root).unwrap().len(), MAX_REPORTS - 1);
        let mut prefs = store.snapshot().preferences;
        prefs.crash_collection = false;
        store.set_preferences(prefs).unwrap();
        record(&root, 10, 100, 0xC0000005).unwrap();
        assert_eq!(list(&root).unwrap().len(), MAX_REPORTS - 1);
        drop(store);
        fs::remove_dir_all(root).unwrap();
    }
}
