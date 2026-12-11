//! Linux: /proc/cpuinfo and /proc/meminfo.

use crate::{normalise_flags, DeviceInfo};
use std::collections::BTreeSet;

pub fn probe() -> DeviceInfo {
    let cpu = std::fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    let mem = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let mut d = parse_cpuinfo(&cpu);
    let (total, avail) = parse_meminfo(&mem);
    d.ram_total_bytes = total;
    d.ram_available_bytes = avail;
    if cpu.is_empty() {
        d.notes.push("/proc/cpuinfo unreadable".into());
    }
    d
}

pub fn parse_cpuinfo(text: &str) -> DeviceInfo {
    let mut d = DeviceInfo::default();
    let mut logical = 0u32;
    let mut cores: BTreeSet<(String, String)> = BTreeSet::new();
    let (mut phys, mut core) = (String::new(), String::new());
    for line in text.lines() {
        let Some((k, v)) = line.split_once(':') else {
            if !phys.is_empty() || !core.is_empty() {
                cores.insert((std::mem::take(&mut phys), std::mem::take(&mut core)));
            }
            continue;
        };
        let (k, v) = (k.trim(), v.trim());
        match k {
            "processor" => logical += 1,
            "model name" | "Model" if d.cpu_model.is_empty() => d.cpu_model = v.to_string(),
            "physical id" => phys = v.to_string(),
            "core id" => core = v.to_string(),
            "flags" | "Features" if d.flags.is_empty() => d.flags = normalise_flags(v.split_whitespace()),
            _ => {}
        }
    }
    if !phys.is_empty() || !core.is_empty() {
        cores.insert((phys, core));
    }
    d.logical_cores = logical;
    d.physical_cores = (!cores.is_empty()).then_some(cores.len() as u32);
    d
}

/// (MemTotal, MemAvailable) in bytes.
pub fn parse_meminfo(text: &str) -> (Option<u64>, Option<u64>) {
    let field = |name: &str| {
        text.lines()
            .find(|l| l.starts_with(name))
            .and_then(|l| l.split_whitespace().nth(1))
            .and_then(|v| v.parse::<u64>().ok())
            .map(|kb| kb * 1024)
    };
    (field("MemTotal:"), field("MemAvailable:"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const CPU: &str = "processor\t: 0\nmodel name\t: Example CPU\nphysical id\t: 0\ncore id\t: 0\nflags\t\t: fpu sse sse2 avx avx2 fma\n\nprocessor\t: 1\nmodel name\t: Example CPU\nphysical id\t: 0\ncore id\t: 0\nflags\t\t: fpu sse sse2 avx avx2 fma\n\nprocessor\t: 2\nphysical id\t: 0\ncore id\t: 1\n\n";

    #[test]
    fn cpuinfo() {
        let d = parse_cpuinfo(CPU);
        assert_eq!(d.logical_cores, 3);
        assert_eq!(d.physical_cores, Some(2));
        assert_eq!(d.cpu_model, "Example CPU");
        assert_eq!(d.kernel_class(), "avx2-fma");
    }

    #[test]
    fn meminfo() {
        let (t, a) = parse_meminfo("MemTotal:       32000000 kB\nMemFree: 1 kB\nMemAvailable:   20000000 kB\n");
        assert_eq!(t, Some(32_000_000 * 1024));
        assert_eq!(a, Some(20_000_000 * 1024));
    }
}
