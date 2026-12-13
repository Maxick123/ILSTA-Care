use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::Arc;

use ilsta_contracts::{CoreState, CoreStatus, RuntimeCapabilities, IPC_CONTRACT_VERSION};
use tokio::sync::{watch, Mutex};
use tokio::task::JoinHandle;

use crate::adaptive::{Capabilities, Profile};
use crate::config::{ConfigurationManager, RuntimeConfig};
use crate::error::{CoreError, ErrorHandler};
use crate::event_bus::{CoreEvent, EventBus};
use crate::health::HealthMonitor;
use crate::module_manager::{CoreModule, ModuleContext, ModuleManager, ModuleState};
use crate::resource::{ComputeBudget, ResourceManager};
use crate::scheduler::TaskScheduler;
use crate::security::{Action, Confirmation, PolicyEngine, PolicyError};
use crate::state::{RuntimePhase, StateManager};
use crate::storage::PerformancePreference;

fn profile_code(profile: Profile) -> u8 {
    match profile {
        Profile::Lite => 0,
        Profile::Balanced => 1,
        Profile::Performance => 2,
    }
}
fn profile_from_code(value: u8) -> Profile {
    match value {
        0 => Profile::Lite,
        2 => Profile::Performance,
        _ => Profile::Balanced,
    }
}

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
    health_period: watch::Sender<std::time::Duration>,
    health_task: Mutex<Option<JoinHandle<()>>>,
    shutdown_lock: Mutex<()>,
    capabilities: Capabilities,
    profile: AtomicU8,
    preference: AtomicU8,
    profile_lock: std::sync::Mutex<()>,
    gaming_priority: AtomicBool,
    power_saving: AtomicBool,
    resource_pressure: AtomicBool,
    resource_pressure_known: AtomicBool,
    policy: Arc<PolicyEngine>,
}

impl CoreRuntime {
    pub async fn start(
        config: RuntimeConfig,
        modules: Vec<Arc<dyn CoreModule>>,
    ) -> Result<Arc<Self>, CoreError> {
        Self::start_with_capabilities(config, modules, Capabilities::detect()).await
    }

    async fn start_with_capabilities(
        config: RuntimeConfig,
        modules: Vec<Arc<dyn CoreModule>>,
        capabilities: Capabilities,
    ) -> Result<Arc<Self>, CoreError> {
        let config = ConfigurationManager::new(config)?;
        let profile = capabilities.recommended();
        let state = Arc::new(StateManager::default());
        state.set_phase(RuntimePhase::Starting);
        let errors = Arc::new(ErrorHandler::new(config.error_history_capacity)?);
        let events = Arc::new(EventBus::new(
            config.event_subscriber_capacity,
            config.event_subscriber_limit,
        )?);
        let resources = ResourceManager::new(config.max_reserved_task_bytes)?;
        let compute = ComputeBudget::new(
            config.max_declared_cpu_milli_percent,
            config.max_gpu_task_bytes,
        );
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
            (Arc::clone(&resources), compute),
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
        let (health_period, period_rx) = watch::channel(config.health_interval);
        let health_task = if modules.is_empty() {
            None
        } else {
            Some(health.spawn_periodic(period_rx, health_rx))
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
        let runtime = Arc::new(Self {
            config,
            state,
            modules,
            events,
            scheduler,
            resources,
            health,
            errors,
            health_shutdown,
            health_period,
            health_task: Mutex::new(health_task),
            shutdown_lock: Mutex::new(()),
            capabilities,
            profile: AtomicU8::new(profile_code(profile)),
            preference: AtomicU8::new(0),
            profile_lock: std::sync::Mutex::new(()),
            gaming_priority: AtomicBool::new(false),
            power_saving: AtomicBool::new(false),
            resource_pressure: AtomicBool::new(false),
            resource_pressure_known: AtomicBool::new(false),
            policy: Arc::new(PolicyEngine::default()),
        });
        // The host may reserve a higher ceiling than the recommended active profile.
        runtime.apply_profile(PerformancePreference::Auto)?;
        Ok(runtime)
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
            contract_version: IPC_CONTRACT_VERSION,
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

    pub fn capabilities(&self) -> RuntimeCapabilities {
        let gaming_priority = self.gaming_priority.load(Ordering::Acquire);
        let power_saving = self.power_saving.load(Ordering::Acquire);
        let resource_pressure = self.resource_pressure.load(Ordering::Acquire);
        let profile = profile_from_code(self.profile.load(Ordering::Acquire));
        let targets = profile.targets(gaming_priority);
        RuntimeCapabilities {
            contract_version: IPC_CONTRACT_VERSION,
            logical_cpus: self.capabilities.logical_cpus,
            physical_memory_bytes: self.capabilities.physical_memory_bytes,
            gpu_memory_bytes: self.capabilities.gpu_memory_bytes,
            profile: match profile {
                Profile::Lite => "lite",
                Profile::Balanced => "balanced",
                Profile::Performance => "performance",
            },
            gaming_priority,
            power_saving,
            resource_pressure: self
                .resource_pressure_known
                .load(Ordering::Acquire)
                .then_some(resource_pressure),
            background_poll_seconds: self.health_period.borrow().as_secs(),
            background_cpu_percent_target: if power_saving || resource_pressure {
                0.0
            } else {
                targets.background_cpu_percent
            },
            task_memory_budget_bytes: self.resources.snapshot().max_reserved_task_bytes,
        }
    }

    pub fn policy(&self) -> Arc<PolicyEngine> {
        Arc::clone(&self.policy)
    }

    /// No OS game process or priority is modified. Only own background queue is paused.
    pub fn set_gaming_priority(
        &self,
        confirmation: Confirmation,
        enabled: bool,
    ) -> Result<(), PolicyError> {
        self.policy
            .consume(confirmation, Action::SetGamingPriority)?;
        self.gaming_priority.store(enabled, Ordering::Release);
        self.update_background_mode();
        Ok(())
    }

    /// Invoked by the host when Windows reports a transition to or from AC power.
    pub fn set_power_saving(&self, enabled: bool) {
        if self.power_saving.swap(enabled, Ordering::AcqRel) != enabled {
            let _guard = self.profile_lock.lock().unwrap_or_else(|e| e.into_inner());
            let _ = self.apply_profile_locked(self.preference());
        }
    }

    pub fn set_resource_pressure(&self, enabled: bool) {
        self.observe_resource_pressure(Some(enabled));
    }

    /// A missing OS signal is reported as unknown. Do not clear an existing
    /// protective restriction until Windows positively reports recovery.
    pub fn observe_resource_pressure(&self, signal: Option<bool>) {
        self.resource_pressure_known
            .store(signal.is_some(), Ordering::Release);
        if let Some(enabled) = signal {
            if self.resource_pressure.swap(enabled, Ordering::AcqRel) != enabled {
                let _guard = self.profile_lock.lock().unwrap_or_else(|e| e.into_inner());
                let _ = self.apply_profile_locked(self.preference());
            }
        }
    }

    fn preference(&self) -> PerformancePreference {
        match self.preference.load(Ordering::Acquire) {
            1 => PerformancePreference::Lite,
            2 => PerformancePreference::Balanced,
            3 => PerformancePreference::Performance,
            _ => PerformancePreference::Auto,
        }
    }

    /// App-owned scheduling limits only. Existing reservations finish; new work obeys the new limits.
    pub fn apply_profile(&self, preference: PerformancePreference) -> Result<(), CoreError> {
        let _guard = self.profile_lock.lock().unwrap_or_else(|e| e.into_inner());
        self.apply_profile_locked(preference)
    }

    fn apply_profile_locked(&self, preference: PerformancePreference) -> Result<(), CoreError> {
        let requested = match preference {
            PerformancePreference::Auto => self.capabilities.recommended(),
            PerformancePreference::Lite => Profile::Lite,
            PerformancePreference::Balanced => Profile::Balanced,
            PerformancePreference::Performance => Profile::Performance,
        };
        let profile = if self.power_saving.load(Ordering::Acquire)
            || self.resource_pressure.load(Ordering::Acquire)
            || self.capabilities.logical_cpus <= 2
            || self
                .capabilities
                .physical_memory_bytes
                .is_some_and(|bytes| bytes <= 4 * 1024 * 1024 * 1024)
        {
            Profile::Lite
        } else {
            requested
        };
        let targets = profile.targets(false);
        self.resources.set_budget(
            targets
                .task_memory_bytes
                .min(self.config.max_reserved_task_bytes),
        )?;
        self.scheduler.set_limits(
            targets
                .background_concurrency
                .min(self.config.max_concurrent_tasks),
            ((targets.background_cpu_percent * 1000.0) as usize)
                .min(self.config.max_declared_cpu_milli_percent),
        )?;
        self.profile.store(profile_code(profile), Ordering::Release);
        self.preference.store(
            match preference {
                PerformancePreference::Auto => 0,
                PerformancePreference::Lite => 1,
                PerformancePreference::Balanced => 2,
                PerformancePreference::Performance => 3,
            },
            Ordering::Release,
        );
        self.update_background_mode();
        Ok(())
    }

    fn update_background_mode(&self) {
        let paused = self.gaming_priority.load(Ordering::Acquire)
            || self.power_saving.load(Ordering::Acquire)
            || self.resource_pressure.load(Ordering::Acquire);
        self.scheduler.set_background_paused(paused);
        let profile = profile_from_code(self.profile.load(Ordering::Acquire));
        self.health_period
            .send_replace(profile.targets(paused).sensor_interval);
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
    use crate::storage::PerformancePreference;
    use std::time::Duration;

    #[tokio::test]
    async fn manual_profile_updates_admission_and_battery_restores_selection() {
        let config = RuntimeConfig {
            max_reserved_task_bytes: 200 * 1024 * 1024,
            max_declared_cpu_milli_percent: 2000,
            max_concurrent_tasks: 4,
            ..RuntimeConfig::default()
        };
        // Exercise all profiles on fixed capable hardware. A two-core hosted
        // runner must still enforce the Lite hardware floor in production.
        let runtime = CoreRuntime::start_with_capabilities(
            config,
            vec![],
            Capabilities {
                logical_cpus: 16,
                physical_memory_bytes: Some(32 * 1024 * 1024 * 1024),
                gpu_memory_bytes: None,
                on_battery: Some(false),
            },
        )
        .await
        .unwrap();
        runtime
            .apply_profile(PerformancePreference::Performance)
            .unwrap();
        assert_eq!(
            runtime.capabilities().task_memory_budget_bytes,
            200 * 1024 * 1024
        );
        assert_eq!(runtime.capabilities().background_poll_seconds, 5);
        runtime.apply_profile(PerformancePreference::Lite).unwrap();
        assert_eq!(
            runtime.capabilities().task_memory_budget_bytes,
            60 * 1024 * 1024
        );
        assert_eq!(runtime.capabilities().background_cpu_percent_target, 0.5);
        assert!(runtime.resources().reserve(80 * 1024 * 1024).is_err());
        runtime
            .apply_profile(PerformancePreference::Performance)
            .unwrap();
        assert!(runtime.resources().reserve(80 * 1024 * 1024).is_ok());
        runtime.set_power_saving(true);
        assert_eq!(
            runtime.capabilities().task_memory_budget_bytes,
            60 * 1024 * 1024
        );
        runtime.set_power_saving(false);
        assert_eq!(
            runtime.capabilities().task_memory_budget_bytes,
            200 * 1024 * 1024
        );
        runtime.shutdown().await.unwrap();
    }

    #[tokio::test]
    async fn manual_performance_cannot_override_weak_hardware_floor() {
        for (logical_cpus, physical_memory_bytes) in
            [(2, 32 * 1024 * 1024 * 1024), (16, 4 * 1024 * 1024 * 1024)]
        {
            let runtime = CoreRuntime::start_with_capabilities(
                RuntimeConfig {
                    max_reserved_task_bytes: 200 * 1024 * 1024,
                    max_declared_cpu_milli_percent: 2000,
                    max_concurrent_tasks: 4,
                    ..RuntimeConfig::default()
                },
                vec![],
                Capabilities {
                    logical_cpus,
                    physical_memory_bytes: Some(physical_memory_bytes),
                    gpu_memory_bytes: None,
                    on_battery: Some(false),
                },
            )
            .await
            .unwrap();
            runtime
                .apply_profile(PerformancePreference::Performance)
                .unwrap();
            assert_eq!(runtime.capabilities().profile, "lite");
            assert_eq!(
                runtime.capabilities().task_memory_budget_bytes,
                60 * 1024 * 1024
            );
            assert_eq!(runtime.capabilities().background_poll_seconds, 60);
            assert!(runtime.resources().reserve(80 * 1024 * 1024).is_err());
            runtime.shutdown().await.unwrap();
        }
    }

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
                                ..TaskSpec::default()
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

    #[tokio::test]
    async fn gaming_mode_requires_confirmation_and_pauses_own_background_queue() {
        let runtime = CoreRuntime::start(RuntimeConfig::default(), vec![])
            .await
            .unwrap();
        let policy = runtime.policy();
        assert_eq!(
            policy
                .prepare("main", Action::SetGamingPriority, false)
                .err(),
            Some(PolicyError::ConfirmationRequired)
        );
        assert!(!runtime.capabilities().gaming_priority);
        let approval = policy
            .prepare("main", Action::SetGamingPriority, true)
            .unwrap();
        runtime.set_gaming_priority(approval, true).unwrap();
        assert!(runtime.capabilities().gaming_priority);
        assert!(runtime.scheduler().background_paused());
        assert_eq!(runtime.capabilities().background_poll_seconds, 60);
        runtime.set_power_saving(true);
        let approval = policy
            .prepare("main", Action::SetGamingPriority, true)
            .unwrap();
        runtime.set_gaming_priority(approval, false).unwrap();
        assert!(runtime.scheduler().background_paused());
        assert!(runtime.capabilities().power_saving);
        runtime.set_power_saving(false);
        assert!(!runtime.scheduler().background_paused());
        assert_eq!(
            runtime.capabilities().background_poll_seconds,
            profile_from_code(runtime.profile.load(Ordering::Acquire))
                .targets(false)
                .sensor_interval
                .as_secs()
        );
        runtime.shutdown().await.unwrap();
    }
}
