use std::collections::VecDeque;
use std::fmt::{Display, Formatter};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoreError {
    InvalidConfig(&'static str),
    InvalidModule(String),
    DuplicateModule(String),
    MissingDependency { module: String, dependency: String },
    DependencyCycle(Vec<String>),
    ModuleFailed { module: String, reason: String },
    ModulePanic(String),
    QueueFull,
    ResourceLimit,
    TaskCancelled,
    TaskTimeout,
    TaskPanic,
    ShuttingDown,
    Interrupted,
}

impl CoreError {
    pub const fn code(&self) -> &'static str {
        match self {
            Self::InvalidConfig(_) => "invalid_config",
            Self::InvalidModule(_) => "invalid_module",
            Self::DuplicateModule(_) => "duplicate_module",
            Self::MissingDependency { .. } => "missing_dependency",
            Self::DependencyCycle(_) => "dependency_cycle",
            Self::ModuleFailed { .. } => "module_failed",
            Self::ModulePanic(_) => "module_panic",
            Self::QueueFull => "queue_full",
            Self::ResourceLimit => "resource_limit",
            Self::TaskCancelled => "task_cancelled",
            Self::TaskTimeout => "task_timeout",
            Self::TaskPanic => "task_panic",
            Self::ShuttingDown => "shutting_down",
            Self::Interrupted => "interrupted",
        }
    }
}

impl Display for CoreError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidConfig(reason) => write!(f, "invalid runtime configuration: {reason}"),
            Self::InvalidModule(id) => write!(f, "invalid module manifest: {id}"),
            Self::DuplicateModule(id) => write!(f, "duplicate module: {id}"),
            Self::MissingDependency { module, dependency } => {
                write!(f, "module {module} requires missing module {dependency}")
            }
            Self::DependencyCycle(path) => {
                write!(f, "module dependency cycle: {}", path.join(" -> "))
            }
            Self::ModuleFailed { module, reason } => write!(f, "module {module} failed: {reason}"),
            Self::ModulePanic(id) => write!(f, "module {id} panicked"),
            Self::QueueFull => f.write_str("task or event queue is full"),
            Self::ResourceLimit => f.write_str("task resource budget exceeded"),
            Self::TaskCancelled => f.write_str("task cancelled"),
            Self::TaskTimeout => f.write_str("task deadline exceeded"),
            Self::TaskPanic => f.write_str("task panicked"),
            Self::ShuttingDown => f.write_str("runtime is shutting down"),
            Self::Interrupted => f.write_str("task interrupted during shutdown"),
        }
    }
}

impl std::error::Error for CoreError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErrorRecord {
    pub sequence: u64,
    pub occurred_at_ms: u64,
    pub code: &'static str,
    pub message: String,
}

pub struct ErrorHandler {
    capacity: usize,
    total: AtomicU64,
    recent: Mutex<VecDeque<ErrorRecord>>,
}

impl ErrorHandler {
    pub fn new(capacity: usize) -> Result<Self, CoreError> {
        if capacity == 0 || capacity > 4096 {
            return Err(CoreError::InvalidConfig("error capacity must be 1..=4096"));
        }
        Ok(Self {
            capacity,
            total: AtomicU64::new(0),
            recent: Mutex::new(VecDeque::with_capacity(capacity)),
        })
    }

    pub fn record(&self, error: &CoreError) -> ErrorRecord {
        let sequence = self.total.fetch_add(1, Ordering::Relaxed) + 1;
        let occurred_at_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        let record = ErrorRecord {
            sequence,
            occurred_at_ms,
            code: error.code(),
            // Arbitrary module messages can contain paths, tokens or user data.
            // Retain only a stable code until consent-aware diagnostics exist.
            message: error.code().to_owned(),
        };
        let mut recent = self.recent.lock().unwrap_or_else(|e| e.into_inner());
        if recent.len() == self.capacity {
            recent.pop_front();
        }
        recent.push_back(record.clone());
        record
    }

    pub fn total(&self) -> u64 {
        self.total.load(Ordering::Relaxed)
    }

    pub fn recent(&self) -> Vec<ErrorRecord> {
        self.recent
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .cloned()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{CoreError, ErrorHandler};

    #[test]
    fn retains_only_recent_errors_with_total_count() {
        let handler = ErrorHandler::new(2).unwrap();
        handler.record(&CoreError::QueueFull);
        handler.record(&CoreError::TaskTimeout);
        handler.record(&CoreError::ResourceLimit);
        assert_eq!(handler.total(), 3);
        let recent = handler.recent();
        assert_eq!(recent.len(), 2);
        assert_eq!(recent[0].code, "task_timeout");
        assert_eq!(recent[1].code, "resource_limit");
    }

    #[test]
    fn private_module_errors_are_redacted_from_history() {
        let handler = ErrorHandler::new(2).unwrap();
        let record = handler.record(&CoreError::ModuleFailed {
            module: "sensor".to_owned(),
            reason: "secret-token=C:/Users/person/private".to_owned(),
        });
        assert_eq!(record.code, "module_failed");
        assert_eq!(record.message, "module_failed");
        assert!(!format!("{:?}", handler.recent()).contains("secret-token"));
    }
}
