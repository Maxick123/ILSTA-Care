//! Read-only Windows hardware discovery probes for ILSTA Care diagnostics research.
//!
//! Each subcommand performs only read operations and reports, for every field, whether it
//! was available or why it was not. Nothing here mutates system state and nothing requires
//! elevation; where elevation would be required the probe records the actual failure.

mod cpu;
mod gpu;
mod pdh;
mod smbios;
mod storage;

use serde_json::{json, Map, Value};
use std::panic::catch_unwind;
use std::time::Instant;

fn probe<F>(name: &str, f: F) -> (String, Value)
where
    F: FnOnce() -> Value,
{
    let started = Instant::now();
    let outcome = catch_unwind(std::panic::AssertUnwindSafe(f));
    let elapsed_ms = started.elapsed().as_millis() as u64;
    let mut body = match outcome {
        Ok(value) => value,
        Err(_) => json!({ "status": "panic", "error": "probe panicked" }),
    };
    if let Value::Object(map) = &mut body {
        map.insert("elapsed_ms".into(), json!(elapsed_ms));
        map.insert("probe".into(), json!(name));
    }
    (name.to_string(), body)
}

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let command = argv.first().map(String::as_str).unwrap_or("all");

    let mut report = Map::new();
    let mut push = |pair: (String, Value)| {
        let (k, v) = pair;
        report.insert(k, v);
    };

    match command {
        "smbios" => push(probe("smbios", smbios::probe)),
        "cpu" => push(probe("cpu", cpu::probe)),
        "gpu" => push(probe("gpu", gpu::probe)),
        "pdh" => push(probe("pdh", pdh::probe)),
        "storage" => push(probe("storage", storage::probe)),
        "all" => {
            push(probe("smbios", smbios::probe));
            push(probe("cpu", cpu::probe));
            push(probe("gpu", gpu::probe));
            push(probe("pdh", pdh::probe));
            push(probe("storage", storage::probe));
        }
        other => {
            eprintln!(
                "unknown command: {other}\nusage: ild-proto [all|smbios|cpu|gpu|pdh|storage]"
            );
            std::process::exit(2);
        }
    }

    let mut root = Map::new();
    root.insert("schema".into(), json!("ild-proto/1"));
    root.insert("captured_at_utc".into(), json!(utc_timestamp()));
    root.insert("host".into(), host_identity());
    let mut report_value = Value::Object(report);
    redact(&mut report_value);
    root.insert("results".into(), report_value);
    root.insert("redacted".into(), json!(true));
    println!(
        "{}",
        serde_json::to_string_pretty(&Value::Object(root)).unwrap_or_else(|_| "{}".into())
    );
}

// Research output is committed to a public repository, so unique device identifiers are masked.
// Model names stay readable because they carry the diagnostic meaning.
fn redact(value: &mut Value) {
    match value {
        Value::Object(map) => {
            for (key, child) in map.iter_mut() {
                let lower = key.to_ascii_lowercase();
                if lower == "serial" || lower == "serial_number" {
                    if let Value::String(text) = child {
                        if text.len() > 3 && !text.chars().all(|c| c == '0' || c == '.') {
                            *text = "REDACTED".into();
                        }
                    }
                    continue;
                }
                redact(child);
            }
        }
        Value::Array(items) => items.iter_mut().for_each(redact),
        _ => {}
    }
}

fn host_identity() -> Value {
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};

    fn reg_string(path: &str, name: &str) -> Option<String> {
        let rc = |s: &str| -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() };
        let sub = rc(path);
        let value = rc(name);
        let mut buf = [0u16; 256];
        let mut size = (buf.len() * 2) as u32;
        let status = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                PCWSTR::from_raw(sub.as_ptr()),
                PCWSTR::from_raw(value.as_ptr()),
                RRF_RT_REG_SZ,
                None,
                Some(buf.as_mut_ptr() as *mut _),
                Some(&mut size),
            )
        };
        if status.is_ok() {
            let len = (size as usize / 2).saturating_sub(1).min(buf.len());
            Some(String::from_utf16_lossy(&buf[..len]).trim().to_string())
        } else {
            None
        }
    }

    const KEY: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    json!({
        "product_name": reg_string(KEY, "ProductName"),
        "display_version": reg_string(KEY, "DisplayVersion"),
        "current_build": reg_string(KEY, "CurrentBuild"),
        "build_revision": reg_string(KEY, "UBR"),
        "edition": reg_string(KEY, "EditionID"),
        "process_bits": if cfg!(target_pointer_width = "64") { 64 } else { 32 },
        "note": "GetVersionEx without an app manifest reports a shimmed 6.2/9200 on modern Windows, so the build is read from the registry instead",
    })
}

fn utc_timestamp() -> String {
    let st = unsafe { windows::Win32::System::SystemInformation::GetSystemTime() };
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z",
        st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute, st.wSecond, st.wMilliseconds
    )
}
