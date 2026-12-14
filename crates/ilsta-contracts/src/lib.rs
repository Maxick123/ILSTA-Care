//! Versioned, read-only contracts for the desktop and core boundary.

use serde::Serialize;

pub const IPC_CONTRACT_VERSION: u32 = 1;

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
    pub contract_version: u32,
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

#[derive(Debug, Clone, Serialize)]
pub struct RuntimeCapabilities {
    pub contract_version: u32,
    pub logical_cpus: usize,
    pub physical_memory_bytes: Option<u64>,
    pub gpu_memory_bytes: Option<u64>,
    pub profile: &'static str,
    pub gaming_priority: bool,
    pub power_saving: bool,
    /// None means the Windows low-memory signal is unavailable, not false.
    pub resource_pressure: Option<bool>,
    pub background_poll_seconds: u64,
    pub background_cpu_percent_target: f32,
    pub task_memory_budget_bytes: usize,
}
