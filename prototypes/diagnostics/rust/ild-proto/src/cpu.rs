//! CPU identity and capability probes through CPUID.
//!
//! CPUID is the only self-describing hardware path that needs no OS mediation, so it answers
//! questions WMI cannot: real feature bits, the hypervisor-present bit (VM detection), the
//! brand string, cache detail, and the firmware-reported base/max frequency in leaf 0x16.

use raw_cpuid::{CacheType, CpuId};
use serde_json::{json, Value};

pub fn probe() -> Value {
    let cpuid = CpuId::new();

    let vendor = cpuid.get_vendor_info().map(|v| v.as_str().to_string());
    let brand = cpuid
        .get_processor_brand_string()
        .map(|b| b.as_str().trim().to_string());

    let mut identity = Value::Null;
    let mut features: Vec<&str> = Vec::new();
    let mut hypervisor_present = false;

    if let Some(f) = cpuid.get_feature_info() {
        identity = json!({
            "stepping": f.stepping_id(),
            "model": f.model_id(),
            "family": f.family_id(),
            "extended_model": f.extended_model_id(),
            "extended_family": f.extended_family_id(),
            "brand_index": f.brand_index(),
            "clflush_line_size": f.cflush_cache_line_size(),
            "max_logical_processors": f.max_logical_processor_ids(),
        });
        hypervisor_present = f.has_hypervisor();
        if f.has_sse2() {
            features.push("sse2");
        }
        if f.has_vmx() {
            features.push("vmx");
        }
        if f.has_avx() {
            features.push("avx");
        }
        if hypervisor_present {
            features.push("hypervisor_present");
        }
    }

    if let Some(e) = cpuid.get_extended_feature_info() {
        if e.has_avx2() {
            features.push("avx2");
        }
        if e.has_avx512f() {
            features.push("avx512f");
        }
        if e.has_bmi2() {
            features.push("bmi2");
        }
    }

    let frequency = cpuid.get_processor_frequency_info().map(|f| {
        json!({
            "base_mhz": f.processor_base_frequency(),
            "max_mhz": f.processor_max_frequency(),
            "bus_mhz": f.bus_frequency(),
            "source": "CPUID leaf 0x16 (absent on many CPUs)",
        })
    });

    let mut caches: Vec<Value> = Vec::new();
    if let Some(iter) = cpuid.get_cache_parameters() {
        for cache in iter {
            let line = cache.coherency_line_size() as u64;
            let ways = cache.associativity() as u64;
            let sets = cache.sets() as u64;
            let size_bytes = if line > 0 && ways > 0 && sets > 0 {
                Some(line * ways * sets)
            } else {
                None
            };
            caches.push(json!({
                "level": cache.level(),
                "type": match cache.cache_type() {
                    CacheType::Data => "data",
                    CacheType::Instruction => "instruction",
                    CacheType::Unified => "unified",
                    CacheType::Null => "null",
                    CacheType::Reserved => "reserved",
                },
                "line_bytes": line,
                "ways": ways,
                "sets": sets,
                "size_bytes": size_bytes,
                "fully_associative": cache.is_fully_associative(),
            }));
        }
    }

    let hypervisor = if hypervisor_present {
        json!(format!(
            "{:?}",
            cpuid.get_hypervisor_info().map(|h| h.identify())
        ))
    } else {
        Value::Null
    };

    json!({
        "status": "ok",
        "source": { "api": "CPUID via raw-cpuid", "requires_admin": false, "requires_driver": false },
        "vendor": vendor,
        "brand_string": brand,
        "identity": identity,
        "features": features,
        "frequency": frequency,
        "caches": caches,
        "hypervisor_present": hypervisor_present,
        "hypervisor": hypervisor,
        "interpretation": {
            "note": "the hypervisor bit is also set inside Windows Sandbox and some OEM hypervisors, so it is a hint, not proof of a virtual machine",
            "vm_confirmation": "combine with SMBIOS system/chassis vendor strings and board identifiers before claiming a VM",
        },
    })
}
