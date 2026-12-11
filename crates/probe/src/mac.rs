//! macOS, best effort, through `sysctl`. Development machines only; the
//! reference machine is Linux.

use crate::{normalise_flags, DeviceInfo};

fn sysctl(name: &str) -> Option<String> {
    let out = std::process::Command::new("sysctl").arg("-n").arg(name).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

pub fn probe() -> DeviceInfo {
    let mut d = DeviceInfo { cpu_model: sysctl("machdep.cpu.brand_string").unwrap_or_default(), ..Default::default() };
    d.physical_cores = sysctl("hw.physicalcpu").and_then(|v| v.parse().ok());
    d.logical_cores = sysctl("hw.logicalcpu").and_then(|v| v.parse().ok()).unwrap_or(0);
    d.ram_total_bytes = sysctl("hw.memsize").and_then(|v| v.parse().ok());
    let mut raw: Vec<String> = Vec::new();
    for key in ["machdep.cpu.features", "machdep.cpu.leaf7_features"] {
        if let Some(v) = sysctl(key) {
            raw.extend(v.split_whitespace().map(String::from));
        }
    }
    if sysctl("hw.optional.AdvSIMD").as_deref() == Some("1") || sysctl("hw.optional.neon").as_deref() == Some("1") {
        raw.push("neon".into());
    }
    if sysctl("hw.optional.arm.FEAT_DotProd").as_deref() == Some("1") {
        raw.push("dotprod".into());
    }
    d.flags = normalise_flags(raw.iter().map(String::as_str));
    d.notes.push("macOS probe is best effort; available memory is not reported".into());
    d
}
