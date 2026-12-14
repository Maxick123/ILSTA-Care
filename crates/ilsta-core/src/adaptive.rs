//! Capability-driven *targets*, not measured consumption or OS-enforced quotas.
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile {
    Lite,
    Balanced,
    Performance,
}

#[derive(Debug, Clone, Copy)]
pub struct Capabilities {
    pub logical_cpus: usize,
    pub physical_memory_bytes: Option<u64>,
    /// GPU discovery starts in Diagnostics. Unknown is not interpreted as zero hardware.
    pub gpu_memory_bytes: Option<u64>,
    pub on_battery: Option<bool>,
}

impl Capabilities {
    pub fn detect() -> Self {
        Self {
            logical_cpus: std::thread::available_parallelism().map_or(1, |cores| cores.get()),
            physical_memory_bytes: physical_memory(),
            gpu_memory_bytes: None,
            on_battery: current_battery_power(),
        }
    }

    pub fn recommended(self) -> Profile {
        match (self.logical_cpus, self.physical_memory_bytes) {
            (0..=2, _) | (_, Some(0..=4_294_967_296)) => Profile::Lite,
            (8.., Some(17_179_869_184..)) => Profile::Performance,
            _ => Profile::Balanced,
        }
    }
}

#[cfg(windows)]
pub fn current_battery_power() -> Option<bool> {
    #[repr(C)]
    struct SystemPowerStatus {
        ac_line_status: u8,
        battery_flag: u8,
        battery_life_percent: u8,
        system_status_flag: u8,
        battery_life_time: u32,
        battery_full_life_time: u32,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetSystemPowerStatus(status: *mut SystemPowerStatus) -> i32;
    }
    let mut status = SystemPowerStatus {
        ac_line_status: 255,
        battery_flag: 255,
        battery_life_percent: 255,
        system_status_flag: 0,
        battery_life_time: u32::MAX,
        battery_full_life_time: u32::MAX,
    };
    // SAFETY: initialized repr(C) structure and exclusive mutable pointer.
    if unsafe { GetSystemPowerStatus(&mut status) } == 0 {
        return None;
    }
    match status.ac_line_status {
        0 => Some(true),
        1 => Some(false),
        _ => None,
    }
}

#[cfg(not(windows))]
pub fn current_battery_power() -> Option<bool> {
    None
}

/// Read-only OS low-memory event. OwnedHandle closes the notification with
/// CloseHandle on drop; no memory load or application-defined threshold is used.
pub struct MemoryPressureProbe {
    #[cfg(windows)]
    handle: Option<std::os::windows::io::OwnedHandle>,
}

impl Default for MemoryPressureProbe {
    fn default() -> Self {
        Self::new()
    }
}

impl MemoryPressureProbe {
    pub fn new() -> Self {
        #[cfg(windows)]
        {
            use std::os::windows::io::FromRawHandle;
            #[link(name = "kernel32")]
            unsafe extern "system" {
                fn CreateMemoryResourceNotification(
                    notification_type: i32,
                ) -> *mut std::ffi::c_void;
            }
            // LowMemoryResourceNotification = 0. NULL signals unsupported/failure.
            let raw = unsafe { CreateMemoryResourceNotification(0) };
            Self {
                handle: (!raw.is_null())
                    .then(|| unsafe { std::os::windows::io::OwnedHandle::from_raw_handle(raw) }),
            }
        }
        #[cfg(not(windows))]
        {
            Self {}
        }
    }

    pub fn query(&self) -> Option<bool> {
        #[cfg(windows)]
        {
            use std::os::windows::io::AsRawHandle;
            #[link(name = "kernel32")]
            unsafe extern "system" {
                fn QueryMemoryResourceNotification(
                    handle: *mut std::ffi::c_void,
                    state: *mut i32,
                ) -> i32;
            }
            let handle = self.handle.as_ref()?;
            let mut low_memory = 0;
            // SAFETY: live owned notification and an exclusive initialized BOOL output.
            (unsafe { QueryMemoryResourceNotification(handle.as_raw_handle(), &mut low_memory) }
                != 0)
                .then_some(low_memory != 0)
        }
        #[cfg(not(windows))]
        {
            None
        }
    }
}

#[cfg(windows)]
fn physical_memory() -> Option<u64> {
    #[repr(C)]
    struct MemoryStatus {
        length: u32,
        load: u32,
        total_phys: u64,
        avail_phys: u64,
        total_page_file: u64,
        avail_page_file: u64,
        total_virtual: u64,
        avail_virtual: u64,
        avail_extended_virtual: u64,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalMemoryStatusEx(status: *mut MemoryStatus) -> i32;
    }
    let mut status = MemoryStatus {
        length: std::mem::size_of::<MemoryStatus>() as u32,
        load: 0,
        total_phys: 0,
        avail_phys: 0,
        total_page_file: 0,
        avail_page_file: 0,
        total_virtual: 0,
        avail_virtual: 0,
        avail_extended_virtual: 0,
    };
    // SAFETY: initialized repr(C) structure with correct length, valid mutable pointer.
    (unsafe { GlobalMemoryStatusEx(&mut status) } != 0).then_some(status.total_phys)
}

#[cfg(not(windows))]
fn physical_memory() -> Option<u64> {
    None
}

#[derive(Debug, Clone, Copy)]
pub struct BudgetTargets {
    /// Share of one logical CPU, a monitoring target, not a hard scheduler limit.
    pub background_cpu_percent: f32,
    /// Upper bound for declared in-flight task memory reservations.
    pub task_memory_bytes: usize,
    /// None means GPU capacity is unknown; GPU work must remain disabled.
    pub gpu_memory_bytes: Option<u64>,
    pub sensor_interval: Duration,
    pub background_concurrency: usize,
}

impl Profile {
    pub fn targets(self, gaming_priority: bool) -> BudgetTargets {
        let (cpu, ram, interval, concurrency) = match self {
            Self::Lite => (0.5, 60, 60, 1),
            Self::Balanced => (1.0, 100, 15, 2),
            Self::Performance => (2.0, 200, 5, 4),
        };
        BudgetTargets {
            background_cpu_percent: if gaming_priority { 0.0 } else { cpu },
            task_memory_bytes: ram * 1024 * 1024,
            gpu_memory_bytes: None,
            sensor_interval: Duration::from_secs(if gaming_priority { 60 } else { interval }),
            background_concurrency: if gaming_priority { 0 } else { concurrency },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weak_capabilities_choose_lite_and_unknown_stays_balanced() {
        let mut caps = Capabilities {
            logical_cpus: 2,
            physical_memory_bytes: None,
            gpu_memory_bytes: None,
            on_battery: None,
        };
        assert_eq!(caps.recommended(), Profile::Lite);
        caps.logical_cpus = 12;
        assert_eq!(caps.recommended(), Profile::Balanced);
        caps.physical_memory_bytes = Some(32 * 1024 * 1024 * 1024);
        assert_eq!(caps.recommended(), Profile::Performance);
    }

    #[test]
    fn gaming_priority_suspends_background_targets() {
        let ordinary = Profile::Balanced.targets(false);
        let gaming = Profile::Balanced.targets(true);
        assert_eq!(ordinary.sensor_interval, Duration::from_secs(15));
        assert_eq!(gaming.background_concurrency, 0);
        assert_eq!(gaming.sensor_interval, Duration::from_secs(60));
        assert!(gaming.gpu_memory_bytes.is_none());
    }
}
