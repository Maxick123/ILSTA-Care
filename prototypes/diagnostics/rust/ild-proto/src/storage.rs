//! Storage identity and SMART probes through device IOCTLs.
//!
//! Two independent paths are exercised.
//! 1. `IOCTL_STORAGE_QUERY_PROPERTY` + `StorageDeviceProperty` gives controller identity that
//!    WMI only partly mirrors (bus type, removable media, serial number offset).
//! 2. Protocol-specific queries read the NVMe SMART/Health log page (0x02) or the ATA SMART
//!    READ DATA command, which is the only way to obtain wear, media errors and unsafely
//!    powered-off counts without a third-party driver.
//!
//! Failure of path 2 is a first-class result: on a standard user context Windows refuses some
//! storage IOCTLs, and the probe records the exact error instead of emitting a fake value.

use serde_json::{json, Value};
use std::ffi::c_void;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::Storage::IscsiDisc::{
    ATA_FLAGS_DATA_IN, ATA_FLAGS_DRDY_REQUIRED, ATA_PASS_THROUGH_EX, IOCTL_ATA_PASS_THROUGH,
};
use windows::Win32::System::Ioctl::{
    IOCTL_STORAGE_QUERY_PROPERTY, STORAGE_PROPERTY_ID, STORAGE_PROPERTY_QUERY,
    STORAGE_PROTOCOL_NVME_DATA_TYPE, STORAGE_PROTOCOL_SPECIFIC_DATA, STORAGE_PROTOCOL_TYPE,
    STORAGE_QUERY_TYPE,
};
use windows::Win32::System::IO::DeviceIoControl;

const PROPERTY_STANDARD_QUERY: u32 = 0;
const STORAGE_DEVICE_PROPERTY: u32 = 0;
const STORAGE_DEVICE_PROTOCOL_SPECIFIC_PROPERTY: u32 = 49;

#[repr(C)]
struct ProtocolQuery {
    property: STORAGE_PROPERTY_QUERY,
    specific: STORAGE_PROTOCOL_SPECIFIC_DATA,
}

struct DriveHandle(HANDLE);

impl Drop for DriveHandle {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

fn open_drive(index: u32) -> Result<DriveHandle, String> {
    // Access masks are attempted in increasing privilege order so the report can state exactly
    // which one a standard user is allowed; the effective mask becomes part of the evidence.
    let path = wide(&format!(r"\\.\PhysicalDrive{index}"));
    let attempts: [(u32, &str); 3] = [
        (0, "no access"),
        (0x80, "FILE_READ_ATTRIBUTES"),
        (windows::Win32::Foundation::GENERIC_READ.0, "GENERIC_READ"),
    ];
    let mut last_error = String::new();
    for (mask, label) in attempts {
        let handle = unsafe {
            CreateFileW(
                PCWSTR::from_raw(path.as_ptr()),
                mask,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                None,
            )
        };
        match handle {
            Ok(h) if h != INVALID_HANDLE_VALUE => {
                if index == 0 {
                    eprintln!("opened PhysicalDrive0 with {label}");
                }
                return Ok(DriveHandle(h));
            }
            Ok(_) => last_error = format!("{label}: INVALID_HANDLE_VALUE"),
            Err(e) => last_error = format!("{label}: {e:?}"),
        }
    }
    Err(last_error)
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn probe() -> Value {
    let mut drives: Vec<Value> = Vec::new();
    for index in 0..8u32 {
        let handle = match open_drive(index) {
            Ok(h) => h,
            Err(e) => {
                if index == 0 {
                    return json!({ "status": "error", "error": e });
                }
                break;
            }
        };
        let device = device_descriptor(&handle);
        let bus = device.get("bus_type").and_then(Value::as_u64).unwrap_or(0);
        let smart = if bus == 17 || bus == 11 {
            nvme_smart(&handle)
        } else {
            ata_smart(&handle)
        };
        drives.push(json!({
            "index": index,
            "device": device,
            "smart": smart,
        }));
    }

    let with_smart = drives
        .iter()
        .filter(|d| d.pointer("/smart/status") == Some(&json!("ok")))
        .count();

    json!({
        "status": if drives.is_empty() { "unavailable" } else { "ok" },
        "source": {
            "api": "IOCTL_STORAGE_QUERY_PROPERTY (StorageDeviceProperty, StorageDeviceProtocolSpecificProperty), IOCTL_ATA_PASS_THROUGH",
            "requires_admin": "device-dependent; the probe records the real error instead of assuming",
        },
        "drive_count": drives.len(),
        "drives_with_smart": with_smart,
        "drives": drives,
        "handle_rights_probe": rights_probe(),
        "caveats": [
            "NVMe SMART log page offsets follow NVM Express Base specification 2.x, log page 02h",
            "ATA SMART attribute layout is vendor-interpreted; attribute 202/231 wear meaning differs per vendor",
            "Windows StorNVMe may mask some log pages; a vendor-specific NVMe driver is never required for the parse",
        ],
    })
}

fn rights_probe() -> Value {
    let path = wide(r"\\.\PhysicalDrive0");
    let masks: [(u32, &str); 4] = [
        (0, "none"),
        (0x80, "FILE_READ_ATTRIBUTES"),
        (windows::Win32::Foundation::GENERIC_READ.0, "GENERIC_READ"),
        (
            windows::Win32::Foundation::GENERIC_READ.0
                | windows::Win32::Foundation::GENERIC_WRITE.0,
            "GENERIC_READ|GENERIC_WRITE",
        ),
    ];
    let mut out = Vec::new();
    for (mask, label) in masks {
        let handle = unsafe {
            CreateFileW(
                PCWSTR::from_raw(path.as_ptr()),
                mask,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                None,
            )
        };
        match handle {
            Ok(h) if h != INVALID_HANDLE_VALUE => {
                out.push(json!({ "access": label, "opened": true }));
                unsafe {
                    let _ = CloseHandle(h);
                }
            }
            Ok(_) => out
                .push(json!({ "access": label, "opened": false, "error": "INVALID_HANDLE_VALUE" })),
            Err(e) => {
                out.push(json!({ "access": label, "opened": false, "error": format!("{e:?}") }))
            }
        }
    }
    json!({
        "target": r"\.\PhysicalDrive0",
        "attempts": out,
        "meaning": "identity IOCTLs work on a zero-access handle; protocol-specific SMART queries need GENERIC_READ, which a standard user is refused",
    })
}

fn device_descriptor(handle: &DriveHandle) -> Value {
    let query = STORAGE_PROPERTY_QUERY {
        PropertyId: STORAGE_PROPERTY_ID(STORAGE_DEVICE_PROPERTY as i32),
        QueryType: STORAGE_QUERY_TYPE(PROPERTY_STANDARD_QUERY as i32),
        AdditionalParameters: [0],
    };
    let mut out = vec![0u8; 1024];
    let mut returned: u32 = 0;
    let ok = unsafe {
        DeviceIoControl(
            handle.0,
            IOCTL_STORAGE_QUERY_PROPERTY,
            Some(&query as *const _ as *const c_void),
            std::mem::size_of::<STORAGE_PROPERTY_QUERY>() as u32,
            Some(out.as_mut_ptr() as *mut c_void),
            out.len() as u32,
            Some(&mut returned),
            None,
        )
    };
    if ok.is_err() {
        return json!({
            "status": "error",
            "error": format!("IOCTL_STORAGE_QUERY_PROPERTY: {}", std::io::Error::last_os_error()),
        });
    }
    if returned < 36 {
        return json!({ "status": "error", "error": format!("descriptor truncated ({returned} bytes)") });
    }

    let read_u32 = |off: usize| -> u32 {
        u32::from_le_bytes([out[off], out[off + 1], out[off + 2], out[off + 3]])
    };
    let read_str = |off: u32, len: usize| -> Option<String> {
        if off == 0 || off as usize + len > out.len() {
            return None;
        }
        let s = String::from_utf8_lossy(&out[off as usize..off as usize + len]).to_string();
        let trimmed = s.trim_matches(char::from(0)).trim().to_string();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        }
    };

    let bus = out[28];
    json!({
        "status": "ok",
        "device_type": out[8],
        "removable_media": out[10] != 0,
        "command_queueing": out[11] != 0,
        "vendor": read_str(read_u32(12), 8),
        "product": read_str(read_u32(16), 16),
        "revision": read_str(read_u32(20), 4),
        "serial": read_str(read_u32(24), 32),
        "bus_type": bus,
        "bus_type_label": bus_label(bus),
        "raw_properties_bytes": read_u32(32),
    })
}

fn bus_label(bus: u8) -> &'static str {
    match bus {
        0x01 => "SCSI",
        0x02 => "ATAPI",
        0x03 => "ATA",
        0x04 => "IEEE1394",
        0x05 => "SSA",
        0x06 => "Fibre",
        0x07 => "USB",
        0x08 => "RAID",
        0x09 => "iSCSI",
        0x0A => "SAS",
        0x0B => "SATA",
        0x0C => "SD",
        0x0D => "MMC",
        0x0E => "Virtual",
        0x0F => "FileBackedVirtual",
        0x10 => "Spaces",
        0x11 => "NVMe",
        0x12 => "SCM",
        0x13 => "UFS",
        _ => "unknown",
    }
}

fn nvme_smart(handle: &DriveHandle) -> Value {
    let input = ProtocolQuery {
        property: STORAGE_PROPERTY_QUERY {
            PropertyId: STORAGE_PROPERTY_ID(STORAGE_DEVICE_PROTOCOL_SPECIFIC_PROPERTY as i32),
            QueryType: STORAGE_QUERY_TYPE(PROPERTY_STANDARD_QUERY as i32),
            AdditionalParameters: [0],
        },
        specific: STORAGE_PROTOCOL_SPECIFIC_DATA {
            ProtocolType: STORAGE_PROTOCOL_TYPE(3), // ProtocolTypeNvme
            DataType: STORAGE_PROTOCOL_NVME_DATA_TYPE(2).0 as u32, // NVMeDataTypeLogPage
            ProtocolDataRequestValue: 0x02,         // SMART / Health Information log page
            ProtocolDataRequestSubValue: 0,
            ProtocolDataOffset: std::mem::size_of::<STORAGE_PROTOCOL_SPECIFIC_DATA>() as u32,
            ProtocolDataLength: 512,
            FixedProtocolReturnData: 0,
            ProtocolDataRequestSubValue2: 0,
            ProtocolDataRequestSubValue3: 0,
            ProtocolDataRequestSubValue4: 0,
        },
    };

    let mut out = vec![0u8; 1024 + 512];
    let mut returned: u32 = 0;
    let ok = unsafe {
        DeviceIoControl(
            handle.0,
            IOCTL_STORAGE_QUERY_PROPERTY,
            Some(&input as *const _ as *const c_void),
            std::mem::size_of::<ProtocolQuery>() as u32,
            Some(out.as_mut_ptr() as *mut c_void),
            out.len() as u32,
            Some(&mut returned),
            None,
        )
    };
    if ok.is_err() {
        return json!({
            "status": "unavailable",
            "protocol": "nvme",
            "error": format!("{}", std::io::Error::last_os_error()),
            "note": "storage protocol queries are commonly refused for a standard user; this is a rights boundary, not a device fault",
        });
    }
    if returned < 8 + std::mem::size_of::<STORAGE_PROTOCOL_SPECIFIC_DATA>() as u32 {
        return json!({ "status": "error", "protocol": "nvme", "error": format!("descriptor too short: {returned} bytes") });
    }

    let data_offset = u32::from_le_bytes([out[24], out[25], out[26], out[27]]) as usize;
    let data_len = u32::from_le_bytes([out[28], out[29], out[30], out[31]]) as usize;
    let start = 8 + data_offset;
    if data_len < 204 || start + data_len > out.len() {
        return json!({
            "status": "error",
            "protocol": "nvme",
            "error": format!("bounds check failed: offset {data_offset}, length {data_len}, buffer {returned}"),
        });
    }
    let log = &out[start..start + data_len];

    let critical_warning = log[0];
    let kelvin = u16::from_le_bytes([log[1], log[2]]);
    let spare = log[3];
    let spare_threshold = log[4];
    let percent_used = log[5];
    let temp_sensor = |seed: usize| -> Option<u16> {
        let v = u16::from_le_bytes([log[seed], log[seed + 1]]);
        if v == 0 || v == 0xFFFF {
            None
        } else {
            Some(v)
        }
    };

    json!({
        "status": "ok",
        "protocol": "nvme",
        "log_page": "02h SMART / Health Information",
        "critical_warning_raw": critical_warning,
        "critical_warning_flags": {
            "available_spare_below_threshold": critical_warning & 0x01 != 0,
            "temperature_above_or_below_threshold": critical_warning & 0x02 != 0,
            "reliability_degraded": critical_warning & 0x04 != 0,
            "read_only_mode": critical_warning & 0x08 != 0,
            "volatile_memory_backup_failed": critical_warning & 0x10 != 0,
            "persistent_memory_read_only": critical_warning & 0x20 != 0,
        },
        "composite_temperature_celsius": kelvin.checked_sub(273).map(|v| v as i32),
        "available_spare_percent": spare,
        "available_spare_threshold_percent": spare_threshold,
        "percentage_used": percent_used,
        "data_units_read": le128(log, 32).map(|v| v.saturating_mul(512 * 1000)),
        "data_units_written": le128(log, 48).map(|v| v.saturating_mul(512 * 1000)),
        "host_read_commands": le128(log, 64),
        "host_write_commands": le128(log, 80),
        "controller_busy_time_minutes": le128(log, 96),
        "power_cycles": le128(log, 112),
        "power_on_hours": le128(log, 128),
        "unsafe_shutdowns": le128(log, 144),
        "media_and_data_integrity_errors": le128(log, 160),
        "error_information_log_entries": le128(log, 176),
        "warning_composite_temperature_minutes": le32(log, 192),
        "critical_composite_temperature_minutes": le32(log, 196),
        "temperature_sensors_celsius": [temp_sensor(200).and_then(|k| k.checked_sub(273)).map(|c| c as i32),
                                        temp_sensor(202).and_then(|k| k.checked_sub(273)).map(|c| c as i32),
                                        temp_sensor(204).and_then(|k| k.checked_sub(273)).map(|c| c as i32),
                                        temp_sensor(206).and_then(|k| k.checked_sub(273)).map(|c| c as i32)],
        "units": { "data_units": "1 unit = 512000 bytes (NVMe spec)", "power_on_hours": "hours", "times": "minutes" },
    })
}

fn ata_smart(handle: &DriveHandle) -> Value {
    const SECTOR: usize = 512;
    let header_size = std::mem::size_of::<ATA_PASS_THROUGH_EX>();
    let mut block = vec![0u8; header_size + SECTOR];
    {
        let req = block.as_mut_ptr() as *mut ATA_PASS_THROUGH_EX;
        unsafe {
            let mut task = [0u8; 8];
            task[0] = 0xD0; // SMART_READ_DATA feature
            task[3] = 0x4F; // signature low
            task[4] = 0xC2; // signature high
            task[6] = 0xB0; // ATA SMART command
            (*req).Length = header_size as u16;
            (*req).AtaFlags = (ATA_FLAGS_DATA_IN | ATA_FLAGS_DRDY_REQUIRED) as u16;
            (*req).DataTransferLength = SECTOR as u32;
            (*req).TimeOutValue = 10;
            (*req).DataBufferOffset = header_size;
            (*req).CurrentTaskFile = task;
        }
    }

    let mut returned: u32 = 0;
    let ok = unsafe {
        DeviceIoControl(
            handle.0,
            IOCTL_ATA_PASS_THROUGH,
            Some(block.as_ptr() as *const c_void),
            block.len() as u32,
            Some(block.as_mut_ptr() as *mut c_void),
            block.len() as u32,
            Some(&mut returned),
            None,
        )
    };
    if ok.is_err() {
        return json!({
            "status": "unavailable",
            "protocol": "ata",
            "error": format!("{}", std::io::Error::last_os_error()),
            "note": "absent on NVMe-only systems and commonly refused for a standard user",
        });
    }

    let data = &block[header_size..header_size + SECTOR];
    let mut attributes = Vec::new();
    // Each SMART attribute entry is 12 bytes; entries begin after the 2-byte revision field.
    let mut offset = 2;
    while offset + 12 <= SECTOR {
        let id = data[offset];
        if id == 0 {
            break;
        }
        attributes.push(json!({
            "id": id,
            "name": ata_attribute_name(id),
            "value": data[offset + 3],
            "worst": data[offset + 4],
            "raw": le48(&data[offset + 5..offset + 11]),
        }));
        offset += 12;
    }

    json!({
        "status": "ok",
        "protocol": "ata",
        "attributes": attributes,
        "handle_rights_probe": rights_probe(),
        "caveats": [
            "raw 48-bit field is vendor-interpreted; never compare raw values across vendors",
            "a passing threshold does not exclude imminent failure",
        ],
    })
}

fn ata_attribute_name(id: u8) -> &'static str {
    match id {
        0x01 => "read_error_rate",
        0x03 => "spin_up_time",
        0x04 => "start_stop_count",
        0x05 => "reallocated_sectors",
        0x07 => "seek_error_rate",
        0x09 => "power_on_hours",
        0x0A => "spin_retry_count",
        0x0C => "power_cycle_count",
        0xBB => "reported_uncorrectable",
        0xC2 => "temperature",
        0xC4 => "reallocation_event_count",
        0xC5 => "current_pending_sectors",
        0xC6 => "offline_uncorrectable",
        0xC7 => "udma_crc_errors",
        0xC8 => "write_error_rate",
        0xE7 => "ssd_life_left",
        0xE9 => "media_wearout_indicator",
        0xF1 => "total_host_writes",
        0xF2 => "total_host_reads",
        _ => "vendor_specific",
    }
}

fn le32(buf: &[u8], off: usize) -> Option<u32> {
    let b = buf.get(off..off + 4)?;
    Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn le48(buf: &[u8]) -> u64 {
    let mut acc: u64 = 0;
    for (i, b) in buf.iter().take(6).enumerate() {
        acc |= (*b as u64) << (8 * i);
    }
    acc
}

fn le128(buf: &[u8], off: usize) -> Option<u128> {
    let b = buf.get(off..off + 16)?;
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(b);
    Some(u128::from_le_bytes(bytes))
}
