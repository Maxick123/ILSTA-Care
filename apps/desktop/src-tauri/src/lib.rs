use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use ilsta_contracts::{CoreStatus, RuntimeCapabilities};
use ilsta_core::{
    adaptive::{current_battery_power, MemoryPressureProbe},
    feedback::{self, FeedbackDraft, FeedbackPreview, FeedbackReport},
    storage::{
        AuditRecord, DurableEvent, EventKind, LocalStore, PerformancePreference, StorageError,
        UserPreferences,
    },
    Action, Capabilities, CoreRuntime, RuntimeConfig,
};
use serde::Serialize;
use tauri::Manager;

pub mod crash_reporter;
use crash_reporter::CrashWatchState;

struct PreferencesState {
    root: Option<PathBuf>,
    store: Mutex<Option<Arc<LocalStore>>>,
    recovery_pending: AtomicBool,
}
impl PreferencesState {
    fn get(&self) -> Result<Arc<LocalStore>, &'static str> {
        let mut current = self
            .store
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(store) = current.as_ref() {
            return Ok(Arc::clone(store));
        }
        let root = self
            .root
            .as_ref()
            .ok_or("Local data directory is unavailable.")?;
        let store = Arc::new(LocalStore::open(root).map_err(|error| match error {
            StorageError::Locked => "Local data is in use by another ILSTA Care process.",
            _ => "Local data could not be opened safely.",
        })?);
        *current = Some(Arc::clone(&store));
        Ok(store)
    }
}
struct FeedbackState(Arc<Mutex<()>>);

#[derive(Serialize)]
struct PreferencesResponse {
    contract_version: u32,
    preferences: UserPreferences,
}

#[derive(Serialize)]
struct CrashReportsResponse {
    contract_version: u32,
    reports: Vec<crash_reporter::CrashEntry>,
}

#[derive(Serialize)]
struct FeedbackResponse {
    contract_version: u32,
    reports: Vec<FeedbackReport>,
    queued_ids: Vec<String>,
}

#[derive(Serialize)]
struct PreviewResponse {
    contract_version: u32,
    preview: FeedbackPreview,
}

#[derive(Serialize)]
struct SavedFeedbackResponse {
    contract_version: u32,
    report: FeedbackReport,
}

#[derive(Serialize)]
struct ExportFeedbackResponse {
    contract_version: u32,
    path: String,
}

#[derive(Serialize)]
struct AuditResponse {
    contract_version: u32,
    entries: Vec<AuditRecord>,
}

#[tauri::command]
fn read_audit(
    window: tauri::WebviewWindow,
    runtime: tauri::State<'_, Arc<CoreRuntime>>,
    storage: tauri::State<'_, PreferencesState>,
) -> Result<AuditResponse, &'static str> {
    if window.label() != "main" {
        return Err("This window cannot read audit entries.");
    }
    runtime
        .policy()
        .authorize_read("main", Action::ReadAudit)
        .map_err(|_| "Read permission denied")?;
    let store = storage.get()?;
    Ok(AuditResponse {
        contract_version: 1,
        entries: store.snapshot().audit,
    })
}

#[tauri::command]
fn preview_feedback(
    window: tauri::WebviewWindow,
    runtime: tauri::State<'_, Arc<CoreRuntime>>,
    draft: FeedbackDraft,
) -> Result<PreviewResponse, &'static str> {
    if window.label() != "main" {
        return Err("This window cannot preview feedback.");
    }
    runtime
        .policy()
        .authorize_read("main", Action::PreviewFeedback)
        .map_err(|_| "Read permission denied")?;
    Ok(PreviewResponse {
        contract_version: 1,
        preview: feedback::preview(draft)
            .map_err(|_| "Invalid feedback or unsupported attachment.")?,
    })
}

#[tauri::command]
fn read_feedback(
    window: tauri::WebviewWindow,
    runtime: tauri::State<'_, Arc<CoreRuntime>>,
    storage: tauri::State<'_, PreferencesState>,
) -> Result<FeedbackResponse, &'static str> {
    if window.label() != "main" {
        return Err("This window cannot read feedback.");
    }
    runtime
        .policy()
        .authorize_read("main", Action::ReadFeedback)
        .map_err(|_| "Read permission denied")?;
    let store = storage.get()?;
    let reports = feedback::list(store.root()).map_err(|_| "Local feedback is unavailable.")?;
    let queued_ids = store
        .snapshot()
        .outbox
        .into_iter()
        .filter(|item| item.kind == EventKind::FeedbackApproved)
        .map(|item| item.event_id)
        .collect();
    Ok(FeedbackResponse {
        contract_version: 1,
        reports,
        queued_ids,
    })
}

#[tauri::command]
async fn queue_feedback(
    window: tauri::WebviewWindow,
    runtime: tauri::State<'_, Arc<CoreRuntime>>,
    storage: tauri::State<'_, PreferencesState>,
    feedback_state: tauri::State<'_, FeedbackState>,
    id: String,
    confirmed: bool,
) -> Result<(), &'static str> {
    if window.label() != "main" || !confirmed {
        return Err("Approval is required.");
    }
    runtime
        .policy()
        .authorize_preference_write("main", Action::QueueFeedback)
        .map_err(|_| "Queue permission denied")?;
    let store = storage.get()?;
    let lock = Arc::clone(&feedback_state.0);
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());
        feedback::load(store.root(), &id).map_err(|_| "The report is unavailable.")?;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        store
            .append_event(
                DurableEvent {
                    event_id: id,
                    kind: EventKind::FeedbackApproved,
                    occurred_at_unix_ms: now,
                },
                true,
            )
            .map_err(|_| "The report is already queued or the queue is full.")?;
        store
            .record_local_action("queue_feedback", "confirmed")
            .map_err(|_| "Queued, but audit could not be recorded.")
    })
    .await
    .map_err(|_| "Queue operation failed.")?
}

#[tauri::command]
async fn save_feedback(
    window: tauri::WebviewWindow,
    runtime: tauri::State<'_, Arc<CoreRuntime>>,
    storage: tauri::State<'_, PreferencesState>,
    feedback_state: tauri::State<'_, FeedbackState>,
    draft: FeedbackDraft,
    reviewed: bool,
) -> Result<SavedFeedbackResponse, &'static str> {
    if window.label() != "main" || !reviewed {
        return Err("The report must be reviewed before saving.");
    }
    runtime
        .policy()
        .authorize_preference_write("main", Action::SaveFeedback)
        .map_err(|_| "Write permission denied")?;
    let store = storage.get()?;
    let lock = Arc::clone(&feedback_state.0);
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());
        let report =
            feedback::save(store.root(), draft).map_err(|_| "Report could not be saved.")?;
        store
            .record_local_action("save_feedback", "allowed")
            .map_err(|_| "Report saved, but audit could not be recorded.")?;
        Ok::<_, &'static str>(SavedFeedbackResponse {
            contract_version: 1,
            report,
        })
    })
    .await
    .map_err(|_| "Report could not be saved.")?
}

#[tauri::command]
async fn export_feedback(
    window: tauri::WebviewWindow,
    runtime: tauri::State<'_, Arc<CoreRuntime>>,
    storage: tauri::State<'_, PreferencesState>,
    id: String,
) -> Result<ExportFeedbackResponse, &'static str> {
    if window.label() != "main" {
        return Err("This window cannot export feedback.");
    }
    runtime
        .policy()
        .authorize_preference_write("main", Action::ExportFeedback)
        .map_err(|_| "Export permission denied")?;
    let store = storage.get()?;
    tauri::async_runtime::spawn_blocking(move || {
        let path =
            feedback::export(store.root(), &id).map_err(|_| "Export could not be created.")?;
        store
            .record_local_action("export_feedback", "allowed")
            .map_err(|_| "Exported, but audit could not be recorded.")?;
        Ok::<_, &'static str>(ExportFeedbackResponse {
            contract_version: 1,
            path: path.to_string_lossy().to_string(),
        })
    })
    .await
    .map_err(|_| "Export could not be created.")?
}

#[tauri::command]
async fn delete_feedback(
    window: tauri::WebviewWindow,
    runtime: tauri::State<'_, Arc<CoreRuntime>>,
    storage: tauri::State<'_, PreferencesState>,
    feedback_state: tauri::State<'_, FeedbackState>,
    id: String,
) -> Result<(), &'static str> {
    if window.label() != "main" {
        return Err("This window cannot delete feedback.");
    }
    runtime
        .policy()
        .authorize_preference_write("main", Action::DeleteFeedback)
        .map_err(|_| "Delete permission denied")?;
    let store = storage.get()?;
    let lock = Arc::clone(&feedback_state.0);
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());
        feedback::load(store.root(), &id).map_err(|_| "The report is unavailable.")?;
        store
            .withdraw_feedback(&id)
            .map_err(|_| "Pending approval could not be withdrawn.")?;
        feedback::delete(store.root(), &id).map_err(|_| "The report could not be deleted.")?;
        store
            .record_local_action("delete_feedback", "allowed")
            .map_err(|_| "Report deleted, but audit could not be recorded.")
    })
    .await
    .map_err(|_| "Delete operation failed.")?
}

#[tauri::command]
fn read_crash_reports(
    window: tauri::WebviewWindow,
    runtime: tauri::State<'_, Arc<CoreRuntime>>,
    storage: tauri::State<'_, PreferencesState>,
) -> Result<CrashReportsResponse, &'static str> {
    if window.label() != "main" {
        return Err("This window cannot read reports.");
    }
    runtime
        .policy()
        .authorize_read("main", Action::ReadCrashReports)
        .map_err(|_| "Read permission denied")?;
    let store = storage.get()?;
    Ok(CrashReportsResponse {
        contract_version: 1,
        reports: crash_reporter::list(store.root())
            .map_err(|_| "Local reports are unavailable.")?,
    })
}

#[tauri::command]
fn delete_crash_report(
    window: tauri::WebviewWindow,
    runtime: tauri::State<'_, Arc<CoreRuntime>>,
    storage: tauri::State<'_, PreferencesState>,
    id: String,
) -> Result<(), &'static str> {
    if window.label() != "main" {
        return Err("This window cannot delete reports.");
    }
    if id.len() > 80 {
        return Err("Invalid report identifier.");
    }
    runtime
        .policy()
        .authorize_preference_write("main", Action::DeleteCrashReport)
        .map_err(|_| "Delete permission denied")?;
    let store = storage.get()?;
    crash_reporter::delete(store.root(), &id).map_err(|_| "Report could not be deleted.")?;
    store
        .record_local_action("delete_crash_report", "allowed")
        .map_err(|_| "Report deleted, but audit could not be recorded.")
}

#[tauri::command]
fn export_crash_report(
    window: tauri::WebviewWindow,
    runtime: tauri::State<'_, Arc<CoreRuntime>>,
    storage: tauri::State<'_, PreferencesState>,
    id: String,
) -> Result<ExportFeedbackResponse, &'static str> {
    if window.label() != "main" || id.len() > 80 {
        return Err("Invalid report request.");
    }
    runtime
        .policy()
        .authorize_preference_write("main", Action::ExportCrashReport)
        .map_err(|_| "Export permission denied")?;
    let store = storage.get()?;
    let path =
        crash_reporter::export(store.root(), &id).map_err(|_| "Export could not be created.")?;
    store
        .record_local_action("export_crash_report", "allowed")
        .map_err(|_| "Export created, but audit could not be recorded.")?;
    Ok(ExportFeedbackResponse {
        contract_version: 1,
        path: path.to_string_lossy().to_string(),
    })
}

#[tauri::command]
fn read_preferences(
    window: tauri::WebviewWindow,
    runtime: tauri::State<'_, Arc<CoreRuntime>>,
    storage: tauri::State<'_, PreferencesState>,
    watcher: tauri::State<'_, Arc<CrashWatchState>>,
) -> Result<PreferencesResponse, &'static str> {
    if window.label() != "main" {
        return Err("This window cannot read preferences.");
    }
    runtime
        .policy()
        .authorize_read("main", Action::ReadPreferences)
        .map_err(|_| "Read permission denied")?;
    let store = storage.get()?;
    if storage.recovery_pending.swap(false, Ordering::AcqRel) {
        let saved = store.snapshot().preferences;
        let _ = runtime.apply_profile(saved.performance_profile);
        if saved.crash_collection && crash_reporter::enable(&watcher, store.root()).is_err() {
            let mut disabled = saved;
            disabled.crash_collection = false;
            let _ = store.set_preferences(disabled);
        }
    }
    Ok(PreferencesResponse {
        contract_version: 1,
        preferences: store.snapshot().preferences,
    })
}

#[tauri::command]
async fn write_preferences(
    window: tauri::WebviewWindow,
    runtime: tauri::State<'_, Arc<CoreRuntime>>,
    storage: tauri::State<'_, PreferencesState>,
    watcher: tauri::State<'_, Arc<CrashWatchState>>,
    preferences: UserPreferences,
) -> Result<PreferencesResponse, &'static str> {
    if window.label() != "main" {
        return Err("This window cannot change preferences.");
    }
    preferences.validate().map_err(|_| "Invalid preferences.")?;
    runtime
        .policy()
        .authorize_preference_write("main", Action::WritePreferences)
        .map_err(|_| "Write permission denied")?;
    let store = storage.get()?;
    let stored = preferences.clone();
    let watcher = Arc::clone(watcher.inner());
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = watcher.write_lock.lock().unwrap_or_else(|e| e.into_inner());
        let previous = store.snapshot().preferences;
        if stored.performance_profile != previous.performance_profile {
            return Err("Scheduling profile requires separate authorization.");
        }
        store
            .set_authorized_preferences(stored.clone())
            .map_err(|_| "Local preferences could not be saved.")?;
        if stored.crash_collection {
            if crash_reporter::enable(&watcher, store.root()).is_err() {
                let _ = store.set_preferences(previous);
                return Err("Local crash monitoring is unavailable.");
            }
        } else {
            crash_reporter::disable(&watcher);
        }
        Ok::<(), &'static str>(())
    })
    .await
    .map_err(|_| "Local preferences could not be saved.")??;
    Ok(PreferencesResponse {
        contract_version: 1,
        preferences,
    })
}

#[tauri::command]
async fn set_runtime_profile(
    window: tauri::WebviewWindow,
    runtime: tauri::State<'_, Arc<CoreRuntime>>,
    storage: tauri::State<'_, PreferencesState>,
    watcher: tauri::State<'_, Arc<CrashWatchState>>,
    profile: PerformancePreference,
    confirmed: bool,
) -> Result<RuntimeCapabilities, &'static str> {
    if window.label() != "main" {
        return Err("This window cannot change scheduling.");
    }
    let confirmation = runtime
        .policy()
        .prepare("main", Action::SetRuntimeProfile, confirmed)
        .map_err(|_| "Profile change requires an explicit selection.")?;
    runtime
        .policy()
        .consume(confirmation, Action::SetRuntimeProfile)
        .map_err(|_| "Profile authorization expired.")?;
    let store = storage.get()?;
    let watcher = Arc::clone(watcher.inner());
    let runtime = Arc::clone(runtime.inner());
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = watcher.write_lock.lock().unwrap_or_else(|e| e.into_inner());
        let previous = store.snapshot().preferences.performance_profile;
        // Check the ceiling before committing a preference that cannot be applied.
        runtime
            .apply_profile(profile)
            .map_err(|_| "This profile exceeds the runtime limits.")?;
        if store.set_authorized_profile(profile).is_err() {
            let _ = runtime.apply_profile(previous);
            return Err("Profile could not be saved.");
        }
        Ok::<RuntimeCapabilities, &'static str>(runtime.capabilities())
    })
    .await
    .map_err(|_| "Profile change was interrupted.")?
}

#[tauri::command]
async fn core_status(
    window: tauri::WebviewWindow,
    runtime: tauri::State<'_, Arc<CoreRuntime>>,
) -> Result<CoreStatus, &'static str> {
    if window.label() != "main" {
        return Err("This window is not authorized to query core status.");
    }
    runtime
        .policy()
        .authorize_read("main", Action::ReadStatus)
        .map_err(|_| "Read permission denied")?;
    Ok(runtime.status())
}

#[tauri::command]
async fn runtime_capabilities(
    window: tauri::WebviewWindow,
    runtime: tauri::State<'_, Arc<CoreRuntime>>,
) -> Result<RuntimeCapabilities, &'static str> {
    if window.label() != "main" {
        return Err("This window is not authorized to query capabilities.");
    }
    runtime
        .policy()
        .authorize_read("main", Action::ReadCapabilities)
        .map_err(|_| "Read permission denied")?;
    Ok(runtime.capabilities())
}

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let detected = Capabilities::detect();
    let targets = ilsta_core::adaptive::Profile::Performance.targets(false);
    let config = RuntimeConfig {
        max_reserved_task_bytes: targets.task_memory_bytes,
        max_concurrent_tasks: targets.background_concurrency,
        max_declared_cpu_milli_percent: (targets.background_cpu_percent * 1000.0) as usize,
        max_gpu_task_bytes: targets.gpu_memory_bytes.unwrap_or(0) as usize,
        health_interval: targets.sensor_interval,
        ..RuntimeConfig::default()
    };
    let runtime = tauri::async_runtime::block_on(CoreRuntime::start(config, vec![]))?;
    runtime.set_power_saving(detected.on_battery == Some(true));
    let memory_pressure = MemoryPressureProbe::new();
    runtime.observe_resource_pressure(memory_pressure.query());
    let power_runtime = Arc::clone(&runtime);
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(15)).await;
            if power_runtime.status().state == ilsta_contracts::CoreState::Stopped {
                break;
            }
            if let Some(on_battery) = current_battery_power() {
                power_runtime.set_power_saving(on_battery);
            }
            power_runtime.observe_resource_pressure(memory_pressure.query());
        }
    });
    let shutdown_runtime = Arc::clone(&runtime);
    let close_started = AtomicBool::new(false);
    let crash_watcher = Arc::new(CrashWatchState::default());
    let startup_watcher = Arc::clone(&crash_watcher);
    let startup_runtime = Arc::clone(&runtime);
    tauri::Builder::default()
        .manage(runtime)
        .manage(crash_watcher)
        .manage(FeedbackState(Arc::new(Mutex::new(()))))
        .setup(move |app| {
            let root = app.path().app_local_data_dir().ok();
            let storage = root
                .as_ref()
                .and_then(|path| LocalStore::open(path).ok())
                .map(Arc::new);
            if let Some(store) = storage.as_ref() {
                let _ =
                    startup_runtime.apply_profile(store.snapshot().preferences.performance_profile);
                if store.snapshot().preferences.crash_collection
                    && crash_reporter::enable(&startup_watcher, store.root()).is_err()
                {
                    let mut preferences = store.snapshot().preferences;
                    preferences.crash_collection = false;
                    let _ = store.set_preferences(preferences);
                }
            }
            app.manage(PreferencesState {
                root,
                recovery_pending: AtomicBool::new(storage.is_none()),
                store: Mutex::new(storage),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            core_status,
            runtime_capabilities,
            read_preferences,
            write_preferences,
            set_runtime_profile,
            read_crash_reports,
            delete_crash_report,
            read_audit,
            preview_feedback,
            read_feedback,
            save_feedback,
            delete_feedback,
            export_feedback,
            export_crash_report,
            queue_feedback
        ])
        .on_window_event(move |window, event| {
            if window.label() != "main" {
                return;
            }
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if shutdown_runtime.status().state != ilsta_contracts::CoreState::Stopped {
                    api.prevent_close();
                    if !close_started.swap(true, Ordering::AcqRel) {
                        let runtime = Arc::clone(&shutdown_runtime);
                        let app = window.app_handle().clone();
                        tauri::async_runtime::spawn(async move {
                            let _ = runtime.shutdown().await;
                            app.exit(0);
                        });
                    }
                }
            }
        })
        .run(tauri::generate_context!())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preferences_reopen_after_another_writer_releases_the_directory() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("ilsta-preferences-retry-{unique}"));
        let first = LocalStore::open(&root).unwrap();
        let state = PreferencesState {
            root: Some(root.clone()),
            store: Mutex::new(None),
            recovery_pending: AtomicBool::new(true),
        };
        assert!(state.get().is_err());
        drop(first);
        assert!(state.get().is_ok());
        assert!(state.get().is_ok());
        drop(state);
        std::fs::remove_dir_all(root).unwrap();
    }
}
