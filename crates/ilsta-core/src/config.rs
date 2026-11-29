use std::ops::Deref;
use std::sync::Arc;
use std::time::Duration;

use crate::error::CoreError;

#[derive(Debug, Clone)]
pub struct RuntimeConfig {
    pub event_subscriber_capacity: usize,
    pub event_subscriber_limit: usize,
    pub task_queue_capacity_per_priority: usize,
    pub max_concurrent_tasks: usize,
    pub max_reserved_task_bytes: usize,
    /// Declared workload admission targets, not enforced OS CPU/GPU quotas.
    pub max_declared_cpu_milli_percent: usize,
    pub max_gpu_task_bytes: usize,
    pub error_history_capacity: usize,
    pub module_start_timeout: Duration,
    pub module_stop_timeout: Duration,
    pub task_shutdown_timeout: Duration,
    pub health_check_timeout: Duration,
    pub health_interval: Duration,
}

impl Default for RuntimeConfig {
    fn default() -> Self {
        Self {
            event_subscriber_capacity: 64,
            event_subscriber_limit: 16,
            task_queue_capacity_per_priority: 16,
            max_concurrent_tasks: 2,
            max_reserved_task_bytes: 64 * 1024 * 1024,
            max_declared_cpu_milli_percent: 1000,
            max_gpu_task_bytes: 0,
            error_history_capacity: 64,
            module_start_timeout: Duration::from_secs(5),
            module_stop_timeout: Duration::from_secs(5),
            task_shutdown_timeout: Duration::from_secs(10),
            health_check_timeout: Duration::from_secs(2),
            health_interval: Duration::from_secs(30),
        }
    }
}

impl RuntimeConfig {
    pub fn validate(&self) -> Result<(), CoreError> {
        if !(1..=4096).contains(&self.event_subscriber_capacity) {
            return Err(CoreError::InvalidConfig(
                "event subscriber capacity must be 1..=4096",
            ));
        }
        if !(1..=256).contains(&self.event_subscriber_limit) {
            return Err(CoreError::InvalidConfig(
                "event subscriber limit must be 1..=256",
            ));
        }
        if !(1..=4096).contains(&self.task_queue_capacity_per_priority) {
            return Err(CoreError::InvalidConfig(
                "task queue capacity must be 1..=4096",
            ));
        }
        if !(1..=128).contains(&self.max_concurrent_tasks) {
            return Err(CoreError::InvalidConfig("task concurrency must be 1..=128"));
        }
        if self.max_reserved_task_bytes == 0 {
            return Err(CoreError::InvalidConfig(
                "task memory budget must be positive",
            ));
        }
        if !(1..=100_000).contains(&self.max_declared_cpu_milli_percent) {
            return Err(CoreError::InvalidConfig(
                "declared CPU budget must be 1..=100000 milli-percent",
            ));
        }
        if !(1..=4096).contains(&self.error_history_capacity) {
            return Err(CoreError::InvalidConfig(
                "error history capacity must be 1..=4096",
            ));
        }
        for value in [
            self.module_start_timeout,
            self.module_stop_timeout,
            self.task_shutdown_timeout,
            self.health_check_timeout,
            self.health_interval,
        ] {
            if value.is_zero() || value > Duration::from_secs(3600) {
                return Err(CoreError::InvalidConfig("timeouts must be >0 and <=1 hour"));
            }
        }
        Ok(())
    }
}

/// Immutable, validated configuration snapshot for the current runtime lifetime.
pub struct ConfigurationManager {
    current: Arc<RuntimeConfig>,
}

impl ConfigurationManager {
    pub fn new(config: RuntimeConfig) -> Result<Self, CoreError> {
        config.validate()?;
        Ok(Self {
            current: Arc::new(config),
        })
    }

    pub fn snapshot(&self) -> Arc<RuntimeConfig> {
        Arc::clone(&self.current)
    }
}

impl Deref for ConfigurationManager {
    type Target = RuntimeConfig;

    fn deref(&self) -> &Self::Target {
        &self.current
    }
}

#[cfg(test)]
mod tests {
    use super::{ConfigurationManager, RuntimeConfig};

    #[test]
    fn rejects_invalid_bounds_before_start() {
        let invalid = RuntimeConfig {
            task_queue_capacity_per_priority: 0,
            ..RuntimeConfig::default()
        };
        assert!(ConfigurationManager::new(invalid).is_err());
        assert!(ConfigurationManager::new(RuntimeConfig::default()).is_ok());
    }
}
