use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use std::time::Duration;

use tokio::sync::watch;
use tokio::task::JoinHandle;
use tokio::time::{interval, timeout, MissedTickBehavior};

use crate::error::{CoreError, ErrorHandler};
use crate::event_bus::{CoreEvent, EventBus};
use crate::module_manager::{ModuleHealth, ModuleManager};

pub struct HealthMonitor {
    modules: Arc<ModuleManager>,
    events: Arc<EventBus>,
    errors: Arc<ErrorHandler>,
    latest: RwLock<HashMap<String, ModuleHealth>>,
    timeout: Duration,
}

impl HealthMonitor {
    pub fn new(
        modules: Arc<ModuleManager>,
        events: Arc<EventBus>,
        errors: Arc<ErrorHandler>,
        timeout: Duration,
    ) -> Arc<Self> {
        Arc::new(Self {
            modules,
            events,
            errors,
            latest: RwLock::new(HashMap::new()),
            timeout,
        })
    }

    pub async fn check_once(&self) {
        for (id, module) in self.modules.running_for_health() {
            let mut task = tokio::spawn(async move { module.health().await });
            let health = match timeout(self.timeout, &mut task).await {
                Ok(Ok(value)) => value,
                Ok(Err(_)) => {
                    self.errors.record(&CoreError::ModulePanic(id.clone()));
                    ModuleHealth::Unhealthy
                }
                Err(_) => {
                    task.abort();
                    let _ = task.await;
                    self.errors.record(&CoreError::ModuleFailed {
                        module: id.clone(),
                        reason: "health check timeout".to_owned(),
                    });
                    ModuleHealth::Unhealthy
                }
            };
            let previous = self
                .latest
                .write()
                .unwrap_or_else(|e| e.into_inner())
                .insert(id.clone(), health);
            if previous != Some(health) {
                self.events.publish(
                    "health",
                    CoreEvent::HealthChanged {
                        module: id,
                        healthy: health == ModuleHealth::Healthy,
                    },
                );
            }
        }
    }

    pub fn unhealthy_count(&self) -> usize {
        self.latest
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .values()
            .filter(|health| **health != ModuleHealth::Healthy)
            .count()
    }

    pub fn snapshot(&self) -> HashMap<String, ModuleHealth> {
        self.latest
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn spawn_periodic(
        self: &Arc<Self>,
        period: Duration,
        mut shutdown: watch::Receiver<bool>,
    ) -> JoinHandle<()> {
        let monitor = Arc::clone(self);
        tokio::spawn(async move {
            let mut ticker = interval(period);
            ticker.set_missed_tick_behavior(MissedTickBehavior::Skip);
            ticker.tick().await;
            loop {
                tokio::select! {
                    _ = shutdown.changed() => break,
                    _ = ticker.tick() => monitor.check_once().await,
                }
            }
        })
    }
}
