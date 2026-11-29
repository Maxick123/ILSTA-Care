//! Raw SMBIOS ingestion through the Win32 firmware table provider ('RSMB').
//!
//! This path needs no elevation and no WMI: `GetSystemFirmwareTable` returns the raw table
//! that firmware handed the OS, so every value can be traced to a SMBIOS structure plus an
//! offset. WMI (`Win32_PhysicalMemory`, `Win32_Processor`) is a derived view of the same data
//! and silently drops fields that firmware did not populate.

use serde_json::{json, Value};
use std::collections::BTreeMap;
use windows::Win32::System::SystemInformation::GetSystemFirmwareTable;

const PROVIDER_RSMB: u32 = 0x5253_4D42; // 'RSMB'

pub fn probe() -> Value {
    let table = match read_raw_table() {
        Ok(t) => t,
        Err(e) => return json!({ "status": "error", "error": e }),
    };
    let mut status = "ok";
    let mut notes: Vec<String> = Vec::new();

    let major = table[1];
    let minor = table[2];
    let dmi_revision = table[3];
    let declared_length = u32::from_le_bytes([table[4], table[5], table[6], table[7]]) as usize;
    let body = &table[8..];
    if declared_length != body.len() {
        notes.push(format!(
            "declared table length {declared_length} differs from available {} bytes",
            body.len()
        ));
        status = "partial";
    }

    let structures = match parse_structures(body) {
        Ok(s) => s,
        Err(e) => return json!({ "status": "error", "error": e }),
    };

    let mut type_histogram: BTreeMap<String, usize> = BTreeMap::new();
    for s in &structures {
        *type_histogram.entry(s.kind.to_string()).or_default() += 1;
    }

    let mut out = json!({
        "status": status,
        "source": { "api": "GetSystemFirmwareTable", "provider": "RSMB", "requires_admin": false },
        "table": {
            "smbios_major": major,
            "smbios_minor": minor,
            "dmi_revision": dmi_revision,
            "bytes": body.len(),
            "structure_count": structures.len(),
            "structure_types": type_histogram,
        },
        "bios": find(&structures, 0).map(|s| string_fields(s, &[(4, "vendor"), (5, "version"), (8, "release_date")])),
        "system": find(&structures, 1).map(|s| {
            let mut v = string_fields(s, &[(4, "manufacturer"), (5, "product"), (6, "version"), (7, "serial"), (25, "sku"), (26, "family")]);
            annotate_identity_confidence(&mut v);
            v
        }),
        "board": find(&structures, 2).map(|s| string_fields(s, &[(4, "manufacturer"), (5, "product"), (6, "version"), (7, "serial")])),
        "chassis": find(&structures, 3).map(|s| {
            let mut v = string_fields(s, &[(4, "manufacturer"), (6, "version"), (7, "serial")]);
            if let Some(obj) = v.as_object_mut() {
                if let Some(byte) = s.byte_at(5) {
                    let code = byte & 0x7F;
                    obj.insert("type_code".into(), json!(code));
                    obj.insert("type_label".into(), json!(chassis_label(code)));
                    obj.insert("is_portable".into(), json!(is_portable(code)));
                }
            }
            v
        }),
        "cpu": find(&structures, 4).map(|s| {
            let mut v = string_fields(s, &[(4, "socket"), (7, "manufacturer"), (16, "version")]);
            if let Some(obj) = v.as_object_mut() {
                obj.insert("max_speed_mhz".into(), json!(s.w16(0x14)));
                obj.insert("current_speed_mhz".into(), json!(s.w16(0x16)));
                obj.insert("external_clock_mhz".into(), json!(s.w16(0x12)));
                obj.insert("core_count".into(), json!(s.w16(0x2A).filter(|v| *v != 0 && *v != 0xFFFF).or(s.byte_at(0x23).map(u16::from))));
                obj.insert("core_enabled".into(), json!(s.w16(0x2C).filter(|v| *v != 0 && *v != 0xFFFF).or(s.byte_at(0x24).map(u16::from))));
                obj.insert("logical_count".into(), json!(s.byte_at(0x25)));
                obj.insert("thread_count".into(), json!(s.w16(0x2E).filter(|v| *v != 0 && *v != 0xFFFF).or(s.byte_at(0x25).map(u16::from))));
                if let Some(status) = s.byte_at(0x18) {
                    obj.insert("status_socket_populated".into(), json!(status & 0x40 != 0));
                    obj.insert("status_cpu_enabled".into(), json!(status & 0x07 == 0x01));
                }
            }
            v
        }),
        "memory_array": find(&structures, 16).map(|s| {
            let mut v = json!({
                "location": s.byte_at(0x04),
                "use": s.byte_at(0x05),
                "error_correction": s.byte_at(0x06),
                "slot_count": s.w16(0x0D),
            });
            let max_kb = s.dword(0x07);
            let extended = s.qword(0x0F);
            if let Some(obj) = v.as_object_mut() {
                obj.insert("max_capacity_kb_legacy".into(), json!(max_kb));
                obj.insert("max_capacity_bytes_extended".into(), json!(extended));
            }
            v
        }),
        "memory_devices": all_of(&structures, 17).map(memory_device).collect::<Vec<_>>(),
        "boot_status": find(&structures, 32).map(|s| {
            let code = s.dword(0x06).unwrap_or(0xFFFF_FFFF);
            json!({
                "boot_status_code": code,
                "interpretation": boot_status_interpretation(code),
            })
        }),
        "notes": notes,
    });

    if out
        .get("memory_devices")
        .and_then(Value::as_array)
        .map(Vec::is_empty)
        .unwrap_or(true)
    {
        if let Some(obj) = out.as_object_mut() {
            obj.insert(
                "memory_devices_note".into(),
                json!("firmware reported no type 17 memory device structures"),
            );
        }
    }

    out
}

fn read_raw_table() -> Result<Vec<u8>, String> {
    let provider =
        windows::Win32::System::SystemInformation::FIRMWARE_TABLE_PROVIDER(PROVIDER_RSMB);
    let size = unsafe { GetSystemFirmwareTable(provider, 0, None) };
    if size == 0 {
        return Err(format!(
            "GetSystemFirmwareTable size query failed: {}",
            std::io::Error::last_os_error()
        ));
    }
    let mut buf = vec![0u8; size as usize];
    let written = unsafe { GetSystemFirmwareTable(provider, 0, Some(&mut buf)) };
    if written == 0 {
        return Err(format!(
            "GetSystemFirmwareTable data query failed: {}",
            std::io::Error::last_os_error()
        ));
    }
    buf.truncate(written as usize);
    if buf.len() < 8 {
        return Err("raw SMBIOS buffer shorter than its 8-byte header".into());
    }
    Ok(buf)
}

struct Structure {
    kind: u8,
    data: Vec<u8>,
    strings: Vec<String>,
}

impl Structure {
    fn byte_at(&self, offset: usize) -> Option<u8> {
        self.data.get(offset).copied()
    }
    fn w16(&self, offset: usize) -> Option<u16> {
        let b = self.data.get(offset..offset + 2)?;
        Some(u16::from_le_bytes([b[0], b[1]]))
    }
    fn dword(&self, offset: usize) -> Option<u32> {
        let b = self.data.get(offset..offset + 4)?;
        Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn qword(&self, offset: usize) -> Option<u64> {
        let b = self.data.get(offset..offset + 8)?;
        Some(u64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }
    fn string_at(&self, offset: usize) -> Option<String> {
        let index = self.byte_at(offset)? as usize;
        if index == 0 {
            return None;
        }
        self.strings
            .get(index - 1)
            .cloned()
            .filter(|s| !s.is_empty())
    }
}

fn parse_structures(body: &[u8]) -> Result<Vec<Structure>, String> {
    // SMBIOS structures are contiguous: a 4-byte header, the formatted area, then the string
    // set terminated by a double NUL. There is no alignment padding between structures, and an
    // empty string set is still two NUL bytes, so the terminator search is the only correct rule.
    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos + 4 <= body.len() {
        let kind = body[pos];
        let length = body[pos + 1] as usize;
        if kind == 0x7F {
            break;
        }
        if length < 4 || pos + length > body.len() {
            // Trailing zero fill is legal after the end-of-table marker and inside OEM areas;
            // skip it, then fail only if a real structure header still cannot be found.
            if body[pos..].iter().all(|&b| b == 0) {
                break;
            }
            let next = body[pos..]
                .windows(2)
                .position(|w| w[0] < 0x80 && w[1] >= 4)
                .map(|p| pos + p);
            match next {
                Some(p) if p + 4 <= body.len() && p + body[p + 1] as usize <= body.len() => {
                    pos = p;
                    continue;
                }
                _ => {
                    return Err(format!(
                        "malformed SMBIOS structure at offset {pos} (type {kind}, length {length})"
                    ))
                }
            }
        }
        let data = body[pos..pos + length].to_vec();
        let mut strings = Vec::new();
        let mut cursor = pos + length;
        while cursor + 1 < body.len() && !(body[cursor] == 0 && body[cursor + 1] == 0) {
            cursor += 1;
        }
        let strings_end = cursor;
        let mut s_start = pos + length;
        while s_start < strings_end {
            let end = body[s_start..strings_end]
                .iter()
                .position(|&b| b == 0)
                .map(|p| s_start + p)
                .unwrap_or(strings_end);
            strings.push(String::from_utf8_lossy(&body[s_start..end]).to_string());
            s_start = end + 1;
        }
        out.push(Structure {
            kind,
            data,
            strings,
        });
        pos = strings_end + 2;
    }
    Ok(out)
}

fn find(structures: &[Structure], kind: u8) -> Option<&Structure> {
    structures.iter().find(|s| s.kind == kind)
}

fn all_of<'a>(structures: &'a [Structure], kind: u8) -> impl Iterator<Item = &'a Structure> + 'a {
    structures.iter().filter(move |s| s.kind == kind)
}

fn string_fields(s: &Structure, fields: &[(usize, &str)]) -> Value {
    let mut v = json!({});
    if let Some(obj) = v.as_object_mut() {
        for (offset, name) in fields {
            obj.insert((*name).to_string(), json!(s.string_at(*offset)));
        }
    }
    v
}

fn annotate_identity_confidence(v: &mut Value) {
    let placeholder = |s: &Option<String>| {
        s.as_deref()
            .map(|x| {
                let t = x.trim();
                t.is_empty()
                    || t.eq_ignore_ascii_case("to be filled by o.e.m.")
                    || t.eq_ignore_ascii_case("default string")
                    || t.eq_ignore_ascii_case("system serial number")
                    || t.eq_ignore_ascii_case("not specified")
                    || t.eq_ignore_ascii_case("invalid")
                    || t.chars().all(|c| c == '0')
                    || t.chars().all(|c| c == '0' || c == '.')
            })
            .unwrap_or(true)
    };
    if let Some(obj) = v.as_object_mut() {
        let serial = obj
            .get("serial")
            .cloned()
            .and_then(|s| s.as_str().map(str::to_string));
        let product = obj
            .get("product")
            .cloned()
            .and_then(|s| s.as_str().map(str::to_string));
        obj.insert("serial_is_placeholder".into(), json!(placeholder(&serial)));
        obj.insert("product_is_generic".into(), json!(placeholder(&product)));
    }
}

fn chassis_label(code: u8) -> &'static str {
    match code {
        0x01 => "Other",
        0x02 => "Unknown",
        0x03 => "Desktop",
        0x04 => "Low profile desktop",
        0x05 => "Pizza box",
        0x06 => "Mini tower",
        0x07 => "Tower",
        0x08 => "Portable",
        0x09 => "Laptop",
        0x0A => "Notebook",
        0x0B => "Hand held",
        0x0C => "Docking station",
        0x0D => "All in one",
        0x0E => "Sub notebook",
        0x0F => "Space-saving",
        0x10 => "Lunch box",
        0x11 => "Main server chassis",
        0x12 => "Expansion chassis",
        0x13 => "Sub chassis",
        0x14 => "Bus expansion chassis",
        0x15 => "Peripheral chassis",
        0x16 => "RAID chassis",
        0x17 => "Rack mount chassis",
        0x18 => "Sealed-case PC",
        0x1E => "Tablet",
        0x1F => "Convertible",
        0x20 => "Detachable",
        0x23 => "Mini PC",
        _ => "Reserved or vendor-specific",
    }
}

fn is_portable(code: u8) -> bool {
    matches!(code, 0x08..=0x0C | 0x0E | 0x1E..=0x20)
}

fn boot_status_interpretation(code: u32) -> Value {
    let label = match code {
        0 => "No errors detected",
        1 => "No bootable media",
        2 => "Normal operating system failed to load",
        3 => "Firmware-detected hardware failure",
        4 => "Operating system-detected hardware failure",
        5 => "User-requested boot",
        6 => "System security violation",
        7 => "Previously requested boot path",
        8 => "System watchdog timer expired",
        0x80..=0x8F => "Vendor OEM-specific",
        0x90..=0x9F => "Product-specific",
        _ => "Reserved / unknown",
    };
    json!(label)
}

fn memory_device(s: &Structure) -> Value {
    let trimmed = |off: usize| s.string_at(off).map(|v| v.trim().to_string());
    let mut v = json!({
        "locator": trimmed(0x10),
        "bank_locator": trimmed(0x11),
        "manufacturer": trimmed(0x17),
        "part_number": trimmed(0x1A),
        "serial": trimmed(0x18),
        "data_width_bits": s.w16(0x0A),
        "total_width_bits": s.w16(0x08),
        "form_factor": s.byte_at(0x0E),
        "memory_type": s.byte_at(0x12),
        "speed_mts": s.w16(0x15),
        "configured_speed_mts": s.w16(0x20),
        "configured_voltage_mv": s.w16(0x26),
    });
    let size = s.w16(0x0C).unwrap_or(0);
    let extended = s.dword(0x1C).unwrap_or(0);
    let capacity_bytes: Option<u64> = if size == 0 {
        Some(0)
    } else if size == 0xFFFF || size == 0x7FFF {
        Some(extended as u64 * 1024 * 1024)
    } else {
        Some(size as u64 * 1024 * 1024)
    };
    let populated = capacity_bytes.map(|b| b > 0).unwrap_or(false);
    if let Some(obj) = v.as_object_mut() {
        obj.insert("capacity_bytes".into(), json!(capacity_bytes));
        obj.insert("populated".into(), json!(populated));
        obj.insert(
            "memory_type_label".into(),
            json!(memory_type_label(s.byte_at(0x12).unwrap_or(0))),
        );
        obj.insert(
            "form_factor_label".into(),
            json!(form_factor_label(s.byte_at(0x0E).unwrap_or(0))),
        );
    }
    v
}

fn form_factor_label(code: u8) -> &'static str {
    match code {
        0x01 => "Other",
        0x02 => "Unknown",
        0x03 => "SIMM",
        0x04 => "SIP",
        0x05 => "Chip",
        0x06 => "DIP",
        0x07 => "ZIP",
        0x08 => "Proprietary card",
        0x09 => "DIMM",
        0x0A => "TSOP",
        0x0B => "Row of chips",
        0x0C => "RIMM",
        0x0D => "SODIMM",
        0x0E => "SRIMM",
        0x0F => "FB-DIMM",
        _ => "Reserved",
    }
}

fn memory_type_label(code: u8) -> &'static str {
    match code {
        0x12 => "DDR",
        0x13 => "DDR2",
        0x18 => "DDR3",
        0x1A => "DDR4",
        0x1B => "LPDDR",
        0x1C => "LPDDR2",
        0x1D => "LPDDR3",
        0x1E => "LPDDR4",
        0x22 => "DDR5",
        0x23 => "LPDDR5",
        0x02 => "Unknown",
        _ => "Other or vendor-specific",
    }
}
