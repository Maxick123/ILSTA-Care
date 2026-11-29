//! Performance counters through PDH using language-neutral counter paths.
//!
//! `PdhAddCounter` takes a *localised* path: on a Russian Windows the English name fails, which
//! is why a diagnostics engine must use `PdhAddEnglishCounter`. This probe exercises both and
//! records the difference, then samples the counters that matter for diagnosis
//! (processor frequency relative to nominal, thermal zone temperature, GPU engine utilisation).

use serde_json::{json, Value};
use windows::core::PCWSTR;
use windows::Win32::System::Performance::{
    PdhAddCounterW, PdhAddEnglishCounterW, PdhCollectQueryData, PdhGetFormattedCounterArrayW,
    PdhGetFormattedCounterValue, PdhOpenQueryW, PDH_FMT_COUNTERVALUE, PDH_FMT_COUNTERVALUE_ITEM_W,
    PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY,
};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn status_label(code: u32) -> String {
    match code {
        0 => "ok".into(),
        0x8000_07D1 => "invalid_handle".into(),
        0x8000_07D2 => "more_data_needed".into(),
        0x8000_07D3 => "no_data".into(),
        0x8000_07D5 => "invalid_data".into(),
        0xC000_0BB8 => "entry_not_found (counter name missing on this OS/locale)".into(),
        0xC000_0BB9 => "counter_name_not_found".into(),
        0xC000_0BBA => "invalid_counter_name".into(),
        0xC000_0BBB => "invalid_counter_path".into(),
        0xC000_0BBC => "unknown_object".into(),
        _ => format!(
            "error 0x{code:08X} ({})",
            std::io::Error::from_raw_os_error(code as i32)
        ),
    }
}

struct Sample {
    label: &'static str,
    path: &'static str,
    array: bool,
}

struct Result_ {
    label: &'static str,
    path: &'static str,
    english_ok: bool,
    error: Option<String>,
    value: Value,
}

pub fn probe() -> Value {
    let query = match open_query() {
        Ok(q) => q,
        Err(e) => return json!({ "status": "error", "error": e }),
    };

    let samples = [
        Sample {
            label: "processor_performance_percent",
            path: r"\Processor Information(_Total)\% Processor Performance",
            array: false,
        },
        Sample {
            label: "processor_utility_percent",
            path: r"\Processor Information(_Total)\% Processor Utility",
            array: false,
        },
        Sample {
            label: "memory_available_mbytes",
            path: r"\Memory\Available MBytes",
            array: false,
        },
        Sample {
            label: "memory_pages_per_sec",
            path: r"\Memory\Pages/sec",
            array: false,
        },
        Sample {
            label: "physical_disk_total_percent_time",
            path: r"\PhysicalDisk(_Total)\% Disk Time",
            array: false,
        },
        Sample {
            label: "thermal_zone_temperature_kelvin",
            path: r"\Thermal Zone Information(*)\Temperature",
            array: true,
        },
        Sample {
            label: "gpu_engine_utilization_percent",
            path: r"\GPU Engine(*)\Utilization Percentage",
            array: true,
        },
    ];

    let mut counters: Vec<(PDH_HCOUNTER, &Sample)> = Vec::new();
    let mut results: Vec<Result_> = Vec::new();

    for s in &samples {
        let path = wide(s.path);
        let mut counter = PDH_HCOUNTER::default();
        let code = unsafe {
            PdhAddEnglishCounterW(query, PCWSTR::from_raw(path.as_ptr()), 0, &mut counter)
        };
        if code != 0 {
            results.push(Result_ {
                label: s.label,
                path: s.path,
                english_ok: false,
                error: Some(status_label(code)),
                value: Value::Null,
            });
            continue;
        }
        counters.push((counter, s));
    }

    // Localised-path control: the same English path through PdhAddCounter, which resolves
    // against the localised counter table. Expected to fail on a non-English Windows.
    let localised_probe = {
        let path = wide(r"\Processor Information(_Total)\% Processor Performance");
        let mut counter = PDH_HCOUNTER::default();
        let code =
            unsafe { PdhAddCounterW(query, PCWSTR::from_raw(path.as_ptr()), 0, &mut counter) };
        json!({
            "path": r"\Processor Information(_Total)\% Processor Performance",
            "api": "PdhAddCounterW (localised resolution)",
            "ok": code == 0,
            "status": status_label(code),
        })
    };

    unsafe {
        let _ = PdhCollectQueryData(query);
    }
    std::thread::sleep(std::time::Duration::from_millis(1500));
    let collect = unsafe { PdhCollectQueryData(query) };
    if collect != 0 {
        return json!({
            "status": "error",
            "error": format!("PdhCollectQueryData: {}", status_label(collect)),
            "add_results": results.iter().map(|r| json!({
                "label": r.label, "path": r.path, "ok": r.english_ok, "error": r.error,
            })).collect::<Vec<_>>(),
        });
    }

    for (counter, s) in counters {
        if s.array {
            results.push(collect_array(counter, s));
        } else {
            results.push(collect_single(counter, s));
        }
    }

    let missing: Vec<&str> = results
        .iter()
        .filter(|r| !r.english_ok)
        .map(|r| r.label)
        .collect();

    json!({
        "status": if missing.len() == results.len() { "unavailable" } else if missing.is_empty() { "ok" } else { "partial" },
        "source": { "api": "PDH with PdhAddEnglishCounter", "requires_admin": false },
        "localised_path_control": localised_probe,
        "counters": results.iter().map(|r| json!({
            "label": r.label,
            "path": r.path,
            "available": r.english_ok,
            "error": r.error,
            "value": r.value,
        })).collect::<Vec<_>>(),
        "missing_counters": missing,
        "interpretation": {
            "processor_performance_percent": "100 = nominal frequency; above 100 means turbo, well below 100 under load is a throttling signal",
            "thermal_zone_temperature_kelvin": "ACPI thermal zone, seldom the CPU package sensor; absence is normal and must read as Unknown, not Healthy",
            "gpu_engine_utilization_percent": "per-process per-engine; instance names carry the adapter LUID, which is the join key with DXGI",
        },
    })
}

fn open_query() -> Result<PDH_HQUERY, String> {
    let mut query = PDH_HQUERY::default();
    let code = unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &mut query) };
    if code != 0 {
        return Err(format!("PdhOpenQueryW: {}", status_label(code)));
    }
    Ok(query)
}

fn collect_single(counter: PDH_HCOUNTER, s: &Sample) -> Result_ {
    let mut value = PDH_FMT_COUNTERVALUE::default();
    let mut kind: u32 = 0;
    let code = unsafe {
        PdhGetFormattedCounterValue(counter, PDH_FMT_DOUBLE, Some(&mut kind), &mut value)
    };
    if code != 0 {
        return Result_ {
            label: s.label,
            path: s.path,
            english_ok: false,
            error: Some(status_label(code)),
            value: Value::Null,
        };
    }
    let dbl = unsafe { value.Anonymous.doubleValue };
    Result_ {
        label: s.label,
        path: s.path,
        english_ok: !dbl.is_nan(),
        error: if dbl.is_nan() {
            Some("counter returned NaN".into())
        } else {
            None
        },
        value: json!(dbl),
    }
}

fn collect_array(counter: PDH_HCOUNTER, s: &Sample) -> Result_ {
    let mut size: u32 = 0;
    let mut count: u32 = 0;
    let code = unsafe {
        PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, None)
    };
    if code != 0x8000_07D2 {
        return Result_ {
            label: s.label,
            path: s.path,
            english_ok: false,
            error: Some(status_label(code)),
            value: Value::Null,
        };
    }
    let item_size = std::mem::size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
    let mut buffer = vec![0u8; size as usize + item_size];
    let items = buffer.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
    let code = unsafe {
        PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, Some(items))
    };
    if code != 0 {
        return Result_ {
            label: s.label,
            path: s.path,
            english_ok: false,
            error: Some(status_label(code)),
            value: Value::Null,
        };
    }
    let mut collected = Vec::new();
    for i in 0..count as usize {
        let item = unsafe { &*items.add(i) };
        let name = unsafe { item.szName.to_string() }.unwrap_or_default();
        let value = unsafe { item.FmtValue.Anonymous.doubleValue };
        collected.push(json!({ "instance": name, "value": value }));
    }
    Result_ {
        label: s.label,
        path: s.path,
        english_ok: !collected.is_empty(),
        error: None,
        value: json!(collected),
    }
}
