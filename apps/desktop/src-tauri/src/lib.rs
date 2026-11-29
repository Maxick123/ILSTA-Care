use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use ilsta_contracts::CoreStatus;
use ilsta_core::{CoreRuntime, RuntimeConfig};
use tauri::Manager;

#[tauri::command]
async fn core_status(
    window: tauri::WebviewWindow,
    runtime: tauri::State<'_, Arc<CoreRuntime>>,
) -> Result<CoreStatus, &'static str> {
    if window.label() != "main" {
        return Err("This window is not authorized to query core status.");
    }
    Ok(runtime.status())
}

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let runtime =
        tauri::async_runtime::block_on(CoreRuntime::start(RuntimeConfig::default(), vec![]))?;
    let shutdown_runtime = Arc::clone(&runtime);
    let close_started = AtomicBool::new(false);
    tauri::Builder::default()
        .manage(runtime)
        .invoke_handler(tauri::generate_handler![core_status])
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
