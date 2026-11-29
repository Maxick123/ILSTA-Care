use std::sync::Arc;

use ilsta_contracts::{CoreState, CoreStatus};
use tokio::sync::{watch, Mutex};
use tokio::task::JoinHandle;

use crate::config::{ConfigurationManager, RuntimeConfig};
use crate::error::{CoreError, ErrorHandler};
use crate::event_bus::{CoreEvent, EventBus};
use crate::health::HealthMonitor;
use crate::module_manager::{CoreModule, ModuleContext, ModuleManager, ModuleState};
use crate::resource::ResourceManager;
use crate::scheduler::TaskScheduler;
use crate::state::{RuntimePhase, StateManager};

pub struct CoreRuntime {
    config: ConfigurationManager,
    state: Arc<StateManager>,
    modules: Arc<ModuleManager>,
    events: Arc<EventBus>,
    scheduler: Arc<TaskScheduler>,
    resources: Arc<ResourceManager>,
    health: Arc<HealthMonitor>,
    errors: Arc<ErrorHandler>,
    health_shutdown: watch::Sender<bool>,
    health_task: Mutex<Option<JoinHandle<()>>>,
    shutdown_lock: Mutex<()>,
}

impl CoreRuntime {
    pub async fn start(
        config: RuntimeConfig,
        modules: Vec<Arc<dyn CoreModule>>,
    ) -> Result<Arc<Self>, CoreError> {
        let config = ConfigurationManager::new(config)?;
        let state = Arc::new(StateManager::default());
        state.set_phase(RuntimePhase::Starting);
        let errors = Arc::new(ErrorHandler::new(config.error_history_capacity)?);
        let events = Arc::new(EventBus::new(
            config.event_subscriber_capacity,
            config.event_subscriber_limit,
        )?);
        let resources = ResourceManager::new(config.max_reserved_task_bytes)?;
        let mut manager = ModuleManager::default();
        for module in modules {
            manager.register(module)?;
        }
        manager.validate()?;
        let modules = Arc::new(manager);
        let scheduler = Arc::new(TaskScheduler::new(
            config.task_queue_capacity_per_priority,
            config.max_concurrent_tasks,
            config.task_shutdown_timeout,
            Arc::clone(&resources),
            Arc::clone(&state),
            Arc::clone(&errors),
            Arc::clone(&events),
        )?);
        let context = ModuleContext {
            scheduler: Arc::clone(&scheduler),
            events: Arc::clone(&events),
        };
        if let Err(error) = modules
            .start_eager(
                context,
                config.module_start_timeout,
                config.module_stop_timeout,
                &errors,
            )
            .await
        {
            let _ = scheduler.shutdown().await;
            state.set_phase(RuntimePhase::Stopped);
            return Err(error);
        }
        let health = HealthMonitor::new(
            Arc::clone(&modules),
            Arc::clone(&events),
            Arc::clone(&errors),
            config.health_check_timeout,
        );
        health.check_once().await;
        let (health_shutdown, health_rx) = watch::channel(false);
        let health_task = if modules.is_empty() {
            None
        } else {
            Some(health.spawn_periodic(config.health_interval, health_rx))
        };
        let degraded = modules
            .states()
            .values()
            .any(|state| *state == ModuleState::Unavailable)
            || health.unhealthy_count() > 0;
        state.set_phase(if degraded {
            RuntimePhase::Degraded
        } else {
            RuntimePhase::Ready
        });
        events.publish("runtime", CoreEvent::RuntimeStarted);
        Ok(Arc::new(Self {
            config,
            state,
            modules,
            events,
            scheduler,
            resources,
            health,
            errors,
            health_shutdown,
            health_task: Mutex::new(health_task),
            shutdown_lock: Mutex::new(()),
        }))
    }

    pub fn status(&self) -> CoreStatus {
        let state = self.state.snapshot();
        let modules = self.modules.states();
        let unavailable = modules
            .values()
            .filter(|value| **value == ModuleState::Unavailable)
            .count();
        let core_state = match state.phase {
            RuntimePhase::Created | RuntimePhase::Starting => CoreState::Starting,
            RuntimePhase::Ready | RuntimePhase::Degraded => {
                if unavailable > 0 || self.health.unhealthy_count() > 0 {
                    CoreState::Degraded
                } else {
                    CoreState::Ready
                }
            }
            RuntimePhase::Stopping => CoreState::Stopping,
            RuntimePhase::Stopped => CoreState::Stopped,
        };
        CoreStatus {
            state: core_state,
            version: env!("CARGO_PKG_VERSION"),
            modules_running: modules
                .values()
                .filter(|value| **value == ModuleState::Running)
                .count(),
            modules_unavailable: unavailable,
            tasks_running: state.tasks_running,
            tasks_queued: state.tasks_queued,
            tasks_completed: state.tasks_completed,
            events_dropped: self.events.dropped(),
            errors_total: self.errors.total(),
        }
    }

    pub fn scheduler(&self) -> Arc<TaskScheduler> {
        Arc::clone(&self.scheduler)
    }

    pub fn events(&self) -> Arc<EventBus> {
        Arc::clone(&self.events)
    }

    pub fn resources(&self) -> Arc<ResourceManager> {
        Arc::clone(&self.resources)
    }

    pub fn errors(&self) -> Arc<ErrorHandler> {
        Arc::clone(&self.errors)
    }

    pub fn health(&self) -> Arc<HealthMonitor> {
        Arc::clone(&self.health)
    }

    pub fn config(&self) -> &RuntimeConfig {
        &self.config
    }

    pub async fn start_module(&self, id: &str) -> Result<(), CoreError> {
        let _lock = self.shutdown_lock.lock().await;
        if !matches!(
            self.state.phase(),
            RuntimePhase::Ready | RuntimePhase::Degraded
        ) {
            return Err(CoreError::ShuttingDown);
        }
        self.modules
            .start_module(
                id,
                ModuleContext {
                    scheduler: Arc::clone(&self.scheduler),
                    events: Arc::clone(&self.events),
                },
                self.config.module_start_timeout,
                self.config.module_stop_timeout,
                &self.errors,
            )
            .await?;
        self.health.check_once().await;
        Ok(())
    }

    pub async fn shutdown(&self) -> Result<(), CoreError> {
        let _lock = self.shutdown_lock.lock().await;
        if !self.state.try_stop() {
            return Ok(());
        }
        self.events.publish("runtime", CoreEvent::RuntimeStopping);
        let _ = self.health_shutdown.send(true);
        if let Some(mut task) = self.health_task.lock().await.take() {
            if tokio::time::timeout(self.config.health_check_timeout, &mut task)
                .await
                .is_err()
            {
                task.abort();
            }
        }
        let module_result = self
            .modules
            .stop_all(self.config.module_stop_timeout, &self.errors)
            .await;
        let task_result = self.scheduler.shutdown().await;
        self.state.set_phase(RuntimePhase::Stopped);
        module_result.and(task_result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scheduler::{TaskPriority, TaskSpec};
    use std::time::Duration;

    #[tokio::test]
    async fn repeated_tasks_leave_no_queued_state_or_resource_reservation() {
        let config = RuntimeConfig {
            task_queue_capacity_per_priority: 32,
            max_concurrent_tasks: 4,
            ..RuntimeConfig::default()
        };
        let runtime = CoreRuntime::start(config, vec![]).await.unwrap();
        for _ in 0..100 {
            let mut handles = Vec::new();
            for _ in 0..16 {
                handles.push(
                    runtime
                        .scheduler()
                        .submit(
                            TaskSpec {
                                priority: TaskPriority::Background,
                                timeout: Duration::from_secs(1),
                                estimated_memory_bytes: 1024,
                            },
                            |_| async { Ok(()) },
                        )
                        .unwrap(),
                );
            }
            for handle in handles {
                handle.wait().await.unwrap();
            }
        }
        assert_eq!(runtime.status().tasks_completed, 1600);
        assert_eq!(runtime.status().tasks_queued, 0);
        assert_eq!(runtime.status().tasks_running, 0);
        assert_eq!(runtime.resources().snapshot().reserved_task_bytes, 0);
        runtime.shutdown().await.unwrap();
    }

    #[tokio::test]
    async fn empty_runtime_starts_and_shuts_down_idempotently() {
        let runtime = CoreRuntime::start(RuntimeConfig::default(), vec![])
            .await
            .unwrap();
        assert_eq!(runtime.status().state, CoreState::Ready);
        runtime.shutdown().await.unwrap();
        runtime.shutdown().await.unwrap();
        assert_eq!(runtime.status().state, CoreState::Stopped);
    }
}
