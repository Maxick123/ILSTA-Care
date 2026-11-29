use std::time::Duration;

use ilsta_core::{CoreRuntime, RuntimeConfig, TaskPriority, TaskSpec};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let seconds: u64 = std::env::args()
        .nth(1)
        .and_then(|value| value.parse().ok())
        .filter(|value| (10..=600).contains(value))
        .unwrap_or(180);
    let runtime = CoreRuntime::start(RuntimeConfig::default(), vec![]).await?;
    println!("pid={} duration_seconds={seconds}", std::process::id());
    for elapsed in 1..=seconds {
        let handle = runtime.scheduler().submit(
            TaskSpec {
                priority: TaskPriority::Background,
                timeout: Duration::from_secs(1),
                estimated_memory_bytes: 1024,
                ..TaskSpec::default()
            },
            |_| async {
                tokio::time::sleep(Duration::from_millis(1)).await;
                Ok(())
            },
        )?;
        handle.wait().await?;
        if elapsed % 30 == 0 {
            let status = runtime.status();
            let resources = runtime.resources().snapshot();
            println!(
                "elapsed={elapsed} completed={} queued={} running={} reserved_bytes={} errors={}",
                status.tasks_completed,
                status.tasks_queued,
                status.tasks_running,
                resources.reserved_task_bytes,
                status.errors_total
            );
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    runtime.shutdown().await?;
    println!("shutdown=ok");
    Ok(())
}
