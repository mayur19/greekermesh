//! Small binary file helpers for reference answers.
//!
//! Every answer file starts with an 8-byte tag, the record count and the
//! seed, so a stale or foreign file is refused rather than misread.

use gm_common::{GmError, GmResult};
use std::path::Path;

pub fn write_answers(path: &Path, tag: &[u8; 8], count: u64, seed: u64, body: &[u8]) -> GmResult<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let mut out = Vec::with_capacity(24 + body.len());
    out.extend_from_slice(tag);
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&seed.to_le_bytes());
    out.extend_from_slice(body);
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, out)?;
    std::fs::rename(tmp, path)?;
    Ok(())
}

/// Returns (count, body).
pub fn read_answers(path: &Path, tag: &[u8; 8], seed: u64) -> GmResult<(u64, Vec<u8>)> {
    let b = std::fs::read(path).map_err(|e| GmError::NotFound(format!("{}: {e}; run `gm gen` first", path.display())))?;
    if b.len() < 24 || &b[..8] != tag {
        return Err(GmError::Invalid(format!("{}: not a {} file", path.display(), String::from_utf8_lossy(tag))));
    }
    let count = u64::from_le_bytes(b[8..16].try_into().expect("8"));
    let s = u64::from_le_bytes(b[16..24].try_into().expect("8"));
    if s != seed {
        return Err(GmError::Invalid(format!("{}: generated with another seed; run `gm gen` again", path.display())));
    }
    Ok((count, b[24..].to_vec()))
}

/// Run `f(i)` for i in 0..n on all cores, collecting results in order.
pub fn par_map<T: Send>(n: u64, threads: usize, f: impl Fn(u64) -> T + Sync) -> Vec<T> {
    let chunk = n.div_ceil(threads.max(1) as u64).max(1);
    let mut parts: Vec<Vec<T>> = Vec::new();
    std::thread::scope(|s| {
        let handles: Vec<_> = (0..threads as u64)
            .map(|t| {
                let f = &f;
                s.spawn(move || {
                    let lo = (t * chunk).min(n);
                    let hi = ((t + 1) * chunk).min(n);
                    (lo..hi).map(f).collect::<Vec<T>>()
                })
            })
            .collect();
        for h in handles {
            parts.push(h.join().expect("worker thread"));
        }
    });
    parts.into_iter().flatten().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn par_map_keeps_order() {
        let v = par_map(1000, 7, |i| i * 2);
        assert_eq!(v.len(), 1000);
        assert!(v.iter().enumerate().all(|(i, x)| *x == i as u64 * 2));
        assert!(par_map(0, 4, |i| i).is_empty());
    }
}
