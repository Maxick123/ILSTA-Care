use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use crate::error::CoreError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResourceSnapshot {
    pub reserved_task_bytes: usize,
    pub peak_reserved_task_bytes: usize,
    pub max_reserved_task_bytes: usize,
}

pub struct ResourceManager {
    budget: AtomicUsize,
    ceiling: usize,
    admission: Mutex<()>,
    reserved: AtomicUsize,
    peak: AtomicUsize,
}

impl ResourceManager {
    pub fn new(budget: usize) -> Result<Arc<Self>, CoreError> {
        if budget == 0 {
            return Err(CoreError::InvalidConfig("resource budget must be positive"));
        }
        Ok(Arc::new(Self {
            budget: AtomicUsize::new(budget),
            ceiling: budget,
            admission: Mutex::new(()),
            reserved: AtomicUsize::new(0),
            peak: AtomicUsize::new(0),
        }))
    }

    pub fn reserve(self: &Arc<Self>, bytes: usize) -> Result<TaskReservation, CoreError> {
        let _admission = self.admission.lock().unwrap_or_else(|e| e.into_inner());
        let mut current = self.reserved.load(Ordering::Relaxed);
        loop {
            let next = current.checked_add(bytes).ok_or(CoreError::ResourceLimit)?;
            if next > self.budget.load(Ordering::Acquire) {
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

    pub fn set_budget(&self, bytes: usize) -> Result<(), CoreError> {
        if bytes == 0 || bytes > self.ceiling {
            return Err(CoreError::ResourceLimit);
        }
        let _admission = self.admission.lock().unwrap_or_else(|e| e.into_inner());
        self.budget.store(bytes, Ordering::Release);
        Ok(())
    }

    pub fn snapshot(&self) -> ResourceSnapshot {
        ResourceSnapshot {
            reserved_task_bytes: self.reserved.load(Ordering::Acquire),
            peak_reserved_task_bytes: self.peak.load(Ordering::Relaxed),
            max_reserved_task_bytes: self.budget.load(Ordering::Acquire),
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

/// Admission control for declared CPU and GPU demand. These are estimates, not OS quotas.
pub struct ComputeBudget {
    cpu_milli_percent: AtomicUsize,
    cpu_ceiling: usize,
    gpu_bytes: usize,
    in_flight: Mutex<(usize, usize)>,
}

impl ComputeBudget {
    pub fn new(cpu_milli_percent: usize, gpu_bytes: usize) -> Arc<Self> {
        Arc::new(Self {
            cpu_milli_percent: AtomicUsize::new(cpu_milli_percent),
            cpu_ceiling: cpu_milli_percent,
            gpu_bytes,
            in_flight: Mutex::new((0, 0)),
        })
    }

    pub fn reserve(
        self: &Arc<Self>,
        cpu: usize,
        gpu: usize,
    ) -> Result<ComputeReservation, CoreError> {
        let mut used = self
            .in_flight
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        let next_cpu = used.0.checked_add(cpu).ok_or(CoreError::ResourceLimit)?;
        let next_gpu = used.1.checked_add(gpu).ok_or(CoreError::ResourceLimit)?;
        if next_cpu > self.cpu_milli_percent.load(Ordering::Acquire) || next_gpu > self.gpu_bytes {
            return Err(CoreError::ResourceLimit);
        }
        *used = (next_cpu, next_gpu);
        Ok(ComputeReservation {
            budget: Arc::clone(self),
            cpu,
            gpu,
        })
    }

    pub fn set_cpu_budget(&self, milli_percent: usize) -> Result<(), CoreError> {
        if milli_percent == 0 || milli_percent > self.cpu_ceiling {
            return Err(CoreError::ResourceLimit);
        }
        let _admission = self.in_flight.lock().unwrap_or_else(|e| e.into_inner());
        self.cpu_milli_percent
            .store(milli_percent, Ordering::Release);
        Ok(())
    }

    pub fn snapshot(&self) -> (usize, usize) {
        *self
            .in_flight
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
    }
}

pub struct ComputeReservation {
    budget: Arc<ComputeBudget>,
    cpu: usize,
    gpu: usize,
}

impl Drop for ComputeReservation {
    fn drop(&mut self) {
        let mut used = self
            .budget
            .in_flight
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        used.0 -= self.cpu;
        used.1 -= self.gpu;
    }
}

#[cfg(test)]
mod tests {
    use super::{ComputeBudget, ResourceManager};

    #[test]
    fn reservation_releases_budget_on_drop() {
        let manager = ResourceManager::new(10).unwrap();
        let first = manager.reserve(7).unwrap();
        assert!(manager.reserve(4).is_err());
        drop(first);
        assert!(manager.reserve(4).is_ok());
        assert_eq!(manager.snapshot().peak_reserved_task_bytes, 7);
    }

    #[test]
    fn compute_reservations_deny_unknown_gpu_and_restore_cpu_after_drop() {
        let budget = ComputeBudget::new(500, 0);
        let first = budget.reserve(400, 0).unwrap();
        assert!(budget.reserve(200, 0).is_err());
        assert!(budget.reserve(0, 1).is_err());
        drop(first);
        assert_eq!(budget.snapshot(), (0, 0));
        assert!(budget.reserve(500, 0).is_ok());
    }
}
