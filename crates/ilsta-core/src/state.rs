use std::sync::atomic::{AtomicU64, AtomicU8, AtomicUsize, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum RuntimePhase {
    Created = 0,
    Starting = 1,
    Ready = 2,
    Degraded = 3,
    Stopping = 4,
    Stopped = 5,
}

impl RuntimePhase {
    fn from_byte(value: u8) -> Self {
        match value {
            1 => Self::Starting,
            2 => Self::Ready,
            3 => Self::Degraded,
            4 => Self::Stopping,
            5 => Self::Stopped,
            _ => Self::Created,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StateSnapshot {
    pub phase: RuntimePhase,
    pub tasks_queued: usize,
    pub tasks_running: usize,
    pub tasks_completed: u64,
}

pub struct StateManager {
    phase: AtomicU8,
    queued: AtomicUsize,
    running: AtomicUsize,
    completed: AtomicU64,
}

impl Default for StateManager {
    fn default() -> Self {
        Self {
            phase: AtomicU8::new(RuntimePhase::Created as u8),
            queued: AtomicUsize::new(0),
            running: AtomicUsize::new(0),
            completed: AtomicU64::new(0),
        }
    }
}

impl StateManager {
    pub fn phase(&self) -> RuntimePhase {
        RuntimePhase::from_byte(self.phase.load(Ordering::Acquire))
    }

    pub fn set_phase(&self, phase: RuntimePhase) {
        self.phase.store(phase as u8, Ordering::Release);
    }

    pub fn try_stop(&self) -> bool {
        loop {
            let current = self.phase.load(Ordering::Acquire);
            if current >= RuntimePhase::Stopping as u8 {
                return false;
            }
            if self
                .phase
                .compare_exchange(
                    current,
                    RuntimePhase::Stopping as u8,
                    Ordering::AcqRel,
                    Ordering::Acquire,
                )
                .is_ok()
            {
                return true;
            }
        }
    }

    pub(crate) fn task_queued(&self) {
        self.queued.fetch_add(1, Ordering::AcqRel);
    }

    pub(crate) fn task_started(&self) {
        self.queued.fetch_sub(1, Ordering::AcqRel);
        self.running.fetch_add(1, Ordering::AcqRel);
    }

    pub(crate) fn queued_finished(&self) {
        self.queued.fetch_sub(1, Ordering::AcqRel);
        self.completed.fetch_add(1, Ordering::AcqRel);
    }

    pub(crate) fn task_rejected(&self) {
        self.queued.fetch_sub(1, Ordering::AcqRel);
    }

    pub(crate) fn running_finished(&self) {
        self.running.fetch_sub(1, Ordering::AcqRel);
        self.completed.fetch_add(1, Ordering::AcqRel);
    }

    pub fn snapshot(&self) -> StateSnapshot {
        StateSnapshot {
            phase: self.phase(),
            tasks_queued: self.queued.load(Ordering::Acquire),
            tasks_running: self.running.load(Ordering::Acquire),
            tasks_completed: self.completed.load(Ordering::Acquire),
        }
    }
}
