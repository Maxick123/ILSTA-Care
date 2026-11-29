//! Versioned, read-only contracts for the desktop and core boundary.

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CoreState {
    Starting,
    Ready,
    Degraded,
    Stopping,
    Stopped,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CoreStatus {
    pub state: CoreState,
    pub version: &'static str,
    pub modules_running: usize,
    pub modules_unavailable: usize,
    pub tasks_running: usize,
    pub tasks_queued: usize,
    pub tasks_completed: u64,
    pub events_dropped: u64,
    pub errors_total: u64,
}
