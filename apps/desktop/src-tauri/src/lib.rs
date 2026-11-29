use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use ilsta_contracts::{CoreStatus, RuntimeCapabilities};
use ilsta_core::{
    adaptive::current_battery_power, Action, Capabilities, CoreRuntime, RuntimeConfig,
};
use tauri::Manager;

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
    tauri::Builder::default()
        .manage(runtime)
        .invoke_handler(tauri::generate_handler![core_status, runtime_capabilities])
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
