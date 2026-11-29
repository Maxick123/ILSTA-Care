//! GPU enumeration through DXGI.
//!
//! DXGI reports every adapter the display stack knows about, including the software adapters
//! that WMI hides, the adapter LUID that performance counters use as a key, and the OS-provided
//! video memory budget. None of this needs elevation.

use serde_json::{json, Value};
use windows::core::Interface;
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, IDXGIAdapter1, IDXGIAdapter3, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE,
    DXGI_MEMORY_SEGMENT_GROUP_LOCAL, DXGI_MEMORY_SEGMENT_GROUP_NON_LOCAL,
    DXGI_QUERY_VIDEO_MEMORY_INFO,
};

fn wide_to_string(raw: &[u16]) -> String {
    let end = raw.iter().position(|&c| c == 0).unwrap_or(raw.len());
    String::from_utf16_lossy(&raw[..end])
}

fn vendor_name(vendor_id: u32) -> &'static str {
    match vendor_id {
        0x8086 => "Intel",
        0x10DE => "NVIDIA",
        0x1002 => "AMD",
        0x1022 => "AMD",
        0x1414 => "Microsoft (Basic Render / WARP)",
        0x5143 => "Qualcomm",
        0x13B5 => "ARM",
        _ => "unknown vendor",
    }
}

pub fn probe() -> Value {
    let factory: windows::core::Result<IDXGIFactory1> = unsafe { CreateDXGIFactory1() };
    let factory = match factory {
        Ok(f) => f,
        Err(e) => {
            return json!({ "status": "error", "error": format!("CreateDXGIFactory1 failed: {e:?}") })
        }
    };

    let mut adapters: Vec<Value> = Vec::new();
    let mut index: u32 = 0;
    loop {
        let adapter: IDXGIAdapter1 = match unsafe { factory.EnumAdapters1(index) } {
            Ok(a) => a,
            Err(_) => break,
        };
        let desc = match unsafe { adapter.GetDesc1() } {
            Ok(d) => d,
            Err(e) => {
                adapters.push(json!({ "index": index, "status": "descriptor_unavailable", "error": format!("{e:?}") }));
                index += 1;
                continue;
            }
        };

        let mut entry = json!({
            "index": index,
            "description": wide_to_string(&desc.Description),
            "vendor_id": format!("0x{:04X}", desc.VendorId),
            "vendor": vendor_name(desc.VendorId),
            "device_id": format!("0x{:04X}", desc.DeviceId),
            "subsystem_id": format!("0x{:08X}", desc.SubSysId),
            "revision": desc.Revision,
            "dedicated_video_memory_bytes": desc.DedicatedVideoMemory as u64,
            "dedicated_system_memory_bytes": desc.DedicatedSystemMemory as u64,
            "shared_system_memory_bytes": desc.SharedSystemMemory as u64,
            "luid": format!("0x{:08X}:0x{:08X}", desc.AdapterLuid.HighPart as u32, desc.AdapterLuid.LowPart),
            "software_adapter": (desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32) != 0,
        });

        if let Ok(adapter3) = adapter.cast::<IDXGIAdapter3>() {
            let mut local: DXGI_QUERY_VIDEO_MEMORY_INFO = unsafe { std::mem::zeroed() };
            let mut non_local: DXGI_QUERY_VIDEO_MEMORY_INFO = unsafe { std::mem::zeroed() };
            let local_ok = unsafe {
                adapter3.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut local)
            }
            .is_ok();
            let non_local_ok = unsafe {
                adapter3.QueryVideoMemoryInfo(
                    0,
                    DXGI_MEMORY_SEGMENT_GROUP_NON_LOCAL,
                    &mut non_local,
                )
            }
            .is_ok();
            if let Some(obj) = entry.as_object_mut() {
                obj.insert(
                    "video_memory_budget".into(),
                    json!({
                        "available": local_ok || non_local_ok,
                        "local": {
                            "budget_bytes": local.Budget,
                            "current_usage_bytes": local.CurrentUsage,
                            "available_for_reservation_bytes": local.AvailableForReservation,
                            "current_reservation_bytes": local.CurrentReservation,
                        },
                        "non_local": {
                            "budget_bytes": non_local.Budget,
                            "current_usage_bytes": non_local.CurrentUsage,
                            "available_for_reservation_bytes": non_local.AvailableForReservation,
                            "current_reservation_bytes": non_local.CurrentReservation,
                        },
                        "caveat": "budget is per-process and becomes authoritative once a D3D12 device exists for this adapter",
                    }),
                );
            }
        }

        adapters.push(entry);
        index += 1;
        if index >= 32 {
            break;
        }
    }

    let hardware_count = adapters
        .iter()
        .filter(|a| {
            !a.get("software_adapter")
                .and_then(Value::as_bool)
                .unwrap_or(false)
        })
        .count();

    json!({
        "status": if adapters.is_empty() { "unavailable" } else { "ok" },
        "source": { "api": "DXGI CreateDXGIFactory1 / IDXGIAdapter3", "requires_admin": false },
        "adapter_count": adapters.len(),
        "hardware_adapter_count": hardware_count,
        "adapters": adapters,
        "notes": [
            "DXGI exposes adapters, not sensors: temperature, fan and power come from vendor SDKs (NVML, ADLX) or board Super I/O",
            "adapter order is not guaranteed to match the display the user sees",
        ],
    })
}
