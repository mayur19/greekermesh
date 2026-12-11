//! Device discovery for the provider daemon (docs/SPEC.md section 9.1).
//!
//! What is done: OS, architecture, CPU model, physical and logical cores,
//! CPU feature flags, total and available memory, free disk space, and the
//! kernel class those flags allow. On Linux these come from /proc; on a Mac
//! from `sysctl`, best effort. Parsing is split from reading so the parsers
//! can be tested with captured text.
//!
//! Still pending: memory bandwidth, CPU utilisation sampling (GM-202) and
//! network measurements (GM-203). Self-reported numbers never decide a
//! provider's quality; measured benchmarks do (GM-211).

pub mod linux;
pub mod mac;

use gm_common::json::Value;
use gm_common::{GmError, GmResult};

/// Feature flags the kernels care about, in a fixed vocabulary.
pub const KNOWN_FLAGS: &[&str] = &["sse", "sse2", "sse4_1", "sse4_2", "avx", "avx2", "fma", "avx512f", "avx512bw", "neon", "dotprod"];

#[derive(Debug, Clone, Default, PartialEq)]
pub struct DeviceInfo {
    pub os: String,
    pub arch: String,
    pub cpu_model: String,
    pub physical_cores: Option<u32>,
    pub logical_cores: u32,
    pub flags: Vec<String>,
    pub ram_total_bytes: Option<u64>,
    pub ram_available_bytes: Option<u64>,
    pub disk_free_bytes: Option<u64>,
    pub notes: Vec<String>,
}

impl DeviceInfo {
    pub fn has(&self, flag: &str) -> bool {
        self.flags.iter().any(|f| f == flag)
    }

    /// The best kernel family these flags allow. Dispatch itself is GM-109.
    pub fn kernel_class(&self) -> &'static str {
        if self.has("avx512f") && self.has("avx512bw") {
            "avx512"
        } else if self.has("avx2") && self.has("fma") {
            "avx2-fma"
        } else if self.has("neon") && self.has("dotprod") {
            "neon-dot"
        } else if self.has("neon") {
            "neon"
        } else {
            "scalar"
        }
    }

    pub fn to_value(&self) -> Value {
        let opt = |v: Option<u64>| v.map(|x| Value::Int(x as i64)).unwrap_or(Value::Null);
        Value::obj(vec![
            ("os", Value::str(self.os.clone())),
            ("arch", Value::str(self.arch.clone())),
            ("cpu_model", Value::str(self.cpu_model.clone())),
            ("physical_cores", opt(self.physical_cores.map(u64::from))),
            ("logical_cores", Value::Int(self.logical_cores as i64)),
            ("flags", Value::Arr(self.flags.iter().cloned().map(Value::Str).collect())),
            ("kernel_class", Value::str(self.kernel_class())),
            ("ram_total_bytes", opt(self.ram_total_bytes)),
            ("ram_available_bytes", opt(self.ram_available_bytes)),
            ("disk_free_bytes", opt(self.disk_free_bytes)),
            ("memory_bandwidth", Value::str("pending: GM-202")),
            ("cpu_utilisation", Value::str("pending: GM-202")),
            ("network", Value::str("pending: GM-203")),
            ("notes", Value::Arr(self.notes.iter().cloned().map(Value::Str).collect())),
        ])
    }
}

/// Keep only flags from KNOWN_FLAGS, mapped from OS spellings, sorted.
pub fn normalise_flags<'a>(raw: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut out: Vec<String> = raw
        .filter_map(|f| {
            let f = f.trim().to_ascii_lowercase();
            let mapped = match f.as_str() {
                "sse4.1" | "sse4_1" => "sse4_1",
                "sse4.2" | "sse4_2" => "sse4_2",
                "avx1.0" | "avx" => "avx",
                "asimd" | "advsimd" | "neon" => "neon",
                "asimddp" | "dotprod" => "dotprod",
                other => other,
            }
            .to_string();
            KNOWN_FLAGS.contains(&mapped.as_str()).then_some(mapped)
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

/// Free bytes on the filesystem holding `dir`, from `df -Pk`.
pub fn disk_free(dir: &std::path::Path) -> Option<u64> {
    let out = std::process::Command::new("df").arg("-Pk").arg(dir).output().ok()?;
    parse_df(&String::from_utf8_lossy(&out.stdout))
}

pub fn parse_df(text: &str) -> Option<u64> {
    let line = text.lines().nth(1)?;
    let kb: u64 = line.split_whitespace().nth(3)?.parse().ok()?;
    Some(kb * 1024)
}

/// Probe this machine.
pub fn probe(data_dir: &std::path::Path) -> DeviceInfo {
    let mut d = if cfg!(target_os = "linux") {
        linux::probe()
    } else if cfg!(target_os = "macos") {
        mac::probe()
    } else {
        DeviceInfo { notes: vec!["unsupported OS: only core count is known".into()], ..Default::default() }
    };
    d.os = std::env::consts::OS.into();
    d.arch = std::env::consts::ARCH.into();
    d.logical_cores = d.logical_cores.max(std::thread::available_parallelism().map(|n| n.get() as u32).unwrap_or(1));
    d.disk_free_bytes = disk_free(data_dir);
    d
}

/// Memory bandwidth estimate in bytes per second (GM-202).
pub fn memory_bandwidth() -> GmResult<f64> {
    Err(GmError::not_implemented("GM-202", "memory bandwidth and CPU utilisation sampling"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_and_classes() {
        let f = normalise_flags("fpu sse sse2 SSE4.1 avx avx2 fma bmi2 avx512f avx512bw".split(' '));
        assert_eq!(f, vec!["avx", "avx2", "avx512bw", "avx512f", "fma", "sse", "sse2", "sse4_1"]);
        let mut d = DeviceInfo { flags: f, ..Default::default() };
        assert_eq!(d.kernel_class(), "avx512");
        d.flags = normalise_flags("asimd asimddp fp".split(' '));
        assert_eq!(d.kernel_class(), "neon-dot");
        d.flags.clear();
        assert_eq!(d.kernel_class(), "scalar");
    }

    #[test]
    fn df_parse() {
        let t = "Filesystem 1024-blocks Used Available Capacity Mounted on\n/dev/sda1 1000 400 600 40% /\n";
        assert_eq!(parse_df(t), Some(600 * 1024));
        assert_eq!(parse_df("garbage"), None);
    }

    #[test]
    fn probe_runs_here() {
        let d = probe(std::path::Path::new("."));
        assert!(d.logical_cores >= 1);
        assert!(!d.os.is_empty());
    }
}
