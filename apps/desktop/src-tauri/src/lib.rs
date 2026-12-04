use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use ilsta_contracts::{CoreStatus, RuntimeCapabilities};
use ilsta_core::{
    adaptive::current_battery_power,
    storage::{LocalStore, UserPreferences},
    Action, Capabilities, CoreRuntime, RuntimeConfig,
};
use serde::Serialize;
use tauri::Manager;

pub mod crash_reporter;
use crash_reporter::CrashWatchState;

struct PreferencesState(Option<Arc<LocalStore>>);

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
    let store = storage.0.as_ref().ok_or("Local reports are unavailable.")?;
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
    let store = storage.0.as_ref().ok_or("Local reports are unavailable.")?;
    crash_reporter::delete(store.root(), &id).map_err(|_| "Report could not be deleted.")
}

#[tauri::command]
fn read_preferences(
    window: tauri::WebviewWindow,
    runtime: tauri::State<'_, Arc<CoreRuntime>>,
    storage: tauri::State<'_, PreferencesState>,
) -> Result<PreferencesResponse, &'static str> {
    if window.label() != "main" {
        return Err("This window cannot read preferences.");
    }
    runtime
        .policy()
        .authorize_read("main", Action::ReadPreferences)
        .map_err(|_| "Read permission denied")?;
    let store = storage
        .0
        .as_ref()
        .ok_or("Local preferences are unavailable.")?;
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
    let store = Arc::clone(
        storage
            .0
            .as_ref()
            .ok_or("Local preferences are unavailable.")?,
    );
    let stored = preferences.clone();
    let watcher = Arc::clone(watcher.inner());
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = watcher.write_lock.lock().unwrap_or_else(|e| e.into_inner());
        let previous = store.snapshot().preferences;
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
    let targets = detected.recommended().targets(false);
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
        }
    });
    let shutdown_runtime = Arc::clone(&runtime);
    let close_started = AtomicBool::new(false);
    let crash_watcher = Arc::new(CrashWatchState::default());
    let startup_watcher = Arc::clone(&crash_watcher);
    tauri::Builder::default()
        .manage(runtime)
        .manage(crash_watcher)
        .setup(move |app| {
            let storage = app
                .path()
                .app_local_data_dir()
                .ok()
                .and_then(|path| LocalStore::open(path).ok())
                .map(Arc::new);
            if let Some(store) = storage.as_ref() {
                if store.snapshot().preferences.crash_collection
                    && crash_reporter::enable(&startup_watcher, store.root()).is_err()
                {
                    let mut preferences = store.snapshot().preferences;
                    preferences.crash_collection = false;
                    let _ = store.set_preferences(preferences);
                }
            }
            app.manage(PreferencesState(storage));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            core_status,
            runtime_capabilities,
            read_preferences,
            write_preferences,
            read_crash_reports,
            delete_crash_report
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
