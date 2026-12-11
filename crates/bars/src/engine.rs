//! Bridge to the C++ engine bars. `gm-engine` prints one `RESULT {json}`
//! line per result; we parse those and re-render them.

use crate::{BarResult, Profile};
use gm_common::json;
use gm_common::{GmError, GmResult};
use std::path::PathBuf;
use std::process::Command;

pub fn binary(p: &Profile) -> PathBuf {
    std::env::var_os("GM_ENGINE").map(PathBuf::from).unwrap_or_else(|| p.repo.join("engine").join("build").join("gm-engine"))
}

fn run(p: &Profile, args: &[&str]) -> GmResult<String> {
    let bin = binary(p);
    if !bin.exists() {
        return Err(GmError::NotFound(format!("{} not found; run scripts/build.sh", bin.display())));
    }
    let out = Command::new(&bin).args(args).arg("--profile").arg(p.name).arg("--repo").arg(&p.repo).output()?;
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    if out.status.code() == Some(EXIT_NOT_IMPLEMENTED) {
        return Err(not_implemented_from(&String::from_utf8_lossy(&out.stderr)));
    }
    if !out.status.success() && !stdout.contains("RESULT ") {
        return Err(GmError::Io(format!("gm-engine {} failed: {}", args.join(" "), String::from_utf8_lossy(&out.stderr).trim())));
    }
    Ok(stdout)
}

/// Exit code gm-engine uses when it hits a planned-but-missing feature.
pub const EXIT_NOT_IMPLEMENTED: i32 = 3;

/// Turn "error: not implemented: WHAT (see GM-nnn in docs/TASKS.md)" back
/// into a NotImplemented error. The strings are leaked: this runs a handful
/// of times per command.
pub fn not_implemented_from(stderr: &str) -> GmError {
    let line = stderr.lines().find(|l| l.contains("not implemented")).unwrap_or(stderr).trim();
    let task = line.find("(see ").map(|i| &line[i + 5..]).and_then(|r| r.split_whitespace().next()).unwrap_or("GM-???");
    let what = line.split("not implemented: ").nth(1).and_then(|r| r.split(" (see ").next()).unwrap_or(line);
    GmError::NotImplemented { task: Box::leak(task.to_string().into_boxed_str()), what: Box::leak(what.to_string().into_boxed_str()) }
}

pub fn parse_results(stdout: &str) -> Vec<BarResult> {
    stdout.lines().filter_map(|l| l.strip_prefix("RESULT ")).filter_map(|j| json::parse(j).ok()).filter_map(|v| BarResult::from_value(&v)).collect()
}

pub fn gen(p: &Profile, what: &str) -> GmResult<()> {
    let out = run(p, &["gen", what])?;
    // The caller prints its own timing line; pass through anything else.
    out.lines().filter(|l| !l.starts_with("gen ")).for_each(|l| println!("{l}"));
    Ok(())
}

pub fn check(p: &Profile, bar: &str) -> GmResult<BarResult> {
    parse_results(&run(p, &["check", bar])?).into_iter().next().ok_or_else(|| GmError::Io(format!("gm-engine check {bar} printed no result")))
}

pub fn selftests(p: &Profile) -> GmResult<Vec<BarResult>> {
    Ok(parse_results(&run(p, &["selftest"])?))
}

/// `gm-engine bench <metric>`: the BENCH value.
pub fn bench(p: &Profile, metric: &str) -> GmResult<f64> {
    let out = run(p, &["bench", metric])?;
    out.lines()
        .filter_map(|l| l.strip_prefix("BENCH "))
        .filter_map(|j| json::parse(j).ok())
        .find_map(|v| match v.get("value") {
            Some(json::Value::Float(f)) => Some(*f),
            Some(json::Value::Int(i)) => Some(*i as f64),
            _ => None,
        })
        .ok_or_else(|| GmError::Io(format!("gm-engine bench {metric} printed no value")))
}

/// Read the agreement answer key written by `gm-engine gen agreement`.
pub mod agreement {
    use super::*;

    pub const RECORD: usize = 128;
    pub const HEADER: usize = 32;

    #[derive(Debug, Clone, PartialEq)]
    pub struct Record {
        pub net: u8,
        pub n_stages: u8,
        pub cuts: [u8; 3],
        pub input: Vec<u32>,
        pub max_new: u32,
        pub expected: Vec<u32>,
        pub min_margin: f32,
    }

    pub const TIE_MARGIN: f32 = 1e-3;
    pub const NET_LAYERS: [u32; 3] = [2, 4, 6];

    impl Record {
        pub fn boundaries(&self) -> Vec<u32> {
            let mut b = vec![0];
            b.extend(self.cuts[..self.n_stages as usize - 1].iter().map(|c| *c as u32));
            b.push(NET_LAYERS[self.net as usize]);
            b
        }

        /// Same rule as engine/bars/agreement.h.
        pub fn tokens_ok(&self, got: &[u32]) -> bool {
            got.len() == self.expected.len() && (got == self.expected.as_slice() || self.min_margin < TIE_MARGIN)
        }

        /// A prefix of what a correct run would stream.
        pub fn prefix_ok(&self, got: &[u32]) -> bool {
            got.len() <= self.expected.len() && (got == &self.expected[..got.len()] || self.min_margin < TIE_MARGIN)
        }
    }

    pub fn read(p: &Profile) -> GmResult<Vec<Record>> {
        let path = p.dir("agreement").join("expected.bin");
        let b = std::fs::read(&path).map_err(|e| GmError::NotFound(format!("{}: {e}; run `gm gen agreement` first", path.display())))?;
        if b.len() < HEADER || &b[..8] != b"GMAGREE1" {
            return Err(GmError::Invalid(format!("{}: bad header", path.display())));
        }
        let n = u64::from_le_bytes(b[8..16].try_into().expect("8")) as usize;
        if b.len() != HEADER + n * RECORD {
            return Err(GmError::Invalid(format!("{}: wrong size", path.display())));
        }
        let u16_at = |r: &[u8], at: usize| u16::from_le_bytes([r[at], r[at + 1]]) as u32;
        Ok((0..n)
            .map(|i| {
                let r = &b[HEADER + i * RECORD..HEADER + (i + 1) * RECORD];
                let (n_in, max_new, n_out) = (r[1] as usize, r[2] as u32, r[8] as usize);
                Record {
                    net: r[0],
                    n_stages: r[3],
                    cuts: [r[4], r[5], r[6]],
                    input: (0..n_in).map(|k| u16_at(r, 16 + 2 * k)).collect(),
                    max_new,
                    expected: (0..n_out).map(|k| u16_at(r, 96 + 2 * k)).collect(),
                    min_margin: f32::from_le_bytes(r[12..16].try_into().expect("4")),
                }
            })
            .collect())
    }
}
