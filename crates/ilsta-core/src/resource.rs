use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use crate::error::CoreError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResourceSnapshot {
    pub reserved_task_bytes: usize,
    pub peak_reserved_task_bytes: usize,
    pub max_reserved_task_bytes: usize,
}

pub struct ResourceManager {
    budget: usize,
    reserved: AtomicUsize,
    peak: AtomicUsize,
}

impl ResourceManager {
    pub fn new(budget: usize) -> Result<Arc<Self>, CoreError> {
        if budget == 0 {
            return Err(CoreError::InvalidConfig("resource budget must be positive"));
        }
        Ok(Arc::new(Self {
            budget,
            reserved: AtomicUsize::new(0),
            peak: AtomicUsize::new(0),
        }))
    }

    pub fn reserve(self: &Arc<Self>, bytes: usize) -> Result<TaskReservation, CoreError> {
        let mut current = self.reserved.load(Ordering::Relaxed);
        loop {
            let next = current.checked_add(bytes).ok_or(CoreError::ResourceLimit)?;
            if next > self.budget {
                return Err(CoreError::ResourceLimit);
            }
            match self.reserved.compare_exchange_weak(
                current,
                next,
                Ordering::AcqRel,
                Ordering::Relaxed,
            ) {
                Ok(_) => {
                    self.peak.fetch_max(next, Ordering::Relaxed);
                    return Ok(TaskReservation {
                        manager: Arc::clone(self),
                        bytes,
                    });
                }
                Err(actual) => current = actual,
            }
        }
    }

    pub fn snapshot(&self) -> ResourceSnapshot {
        ResourceSnapshot {
            reserved_task_bytes: self.reserved.load(Ordering::Acquire),
            peak_reserved_task_bytes: self.peak.load(Ordering::Relaxed),
            max_reserved_task_bytes: self.budget,
        }
    }
}

pub struct TaskReservation {
    manager: Arc<ResourceManager>,
    bytes: usize,
}

impl Drop for TaskReservation {
    fn drop(&mut self) {
        self.manager
            .reserved
            .fetch_sub(self.bytes, Ordering::AcqRel);
    }
}

#[cfg(test)]
mod tests {
    use super::ResourceManager;

    #[test]
    fn reservation_releases_budget_on_drop() {
        let manager = ResourceManager::new(10).unwrap();
        let first = manager.reserve(7).unwrap();
        assert!(manager.reserve(4).is_err());
        drop(first);
        assert!(manager.reserve(4).is_ok());
        assert_eq!(manager.snapshot().peak_reserved_task_bytes, 7);
    }
}
