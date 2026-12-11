//! Latency recording for runners and the bench harness.

use std::time::Instant;

#[derive(Default, Clone, Debug)]
pub struct Latencies {
    nanos: Vec<u64>,
}

impl Latencies {
    pub fn record_since(&mut self, start: Instant) {
        self.nanos.push(start.elapsed().as_nanos() as u64);
    }

    pub fn push_nanos(&mut self, n: u64) {
        self.nanos.push(n);
    }

    pub fn len(&self) -> usize {
        self.nanos.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nanos.is_empty()
    }

    /// Percentile in milliseconds (nearest-rank). `None` when empty.
    pub fn percentile_ms(&self, p: f64) -> Option<f64> {
        if self.nanos.is_empty() {
            return None;
        }
        let mut sorted = self.nanos.clone();
        sorted.sort_unstable();
        let rank = ((p / 100.0) * sorted.len() as f64).ceil().max(1.0) as usize;
        Some(sorted[rank.min(sorted.len()) - 1] as f64 / 1e6)
    }
}

/// Peak resident set size of this process in bytes, where the OS exposes it.
pub fn peak_rss_bytes() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = status.lines().find(|l| l.starts_with("VmHWM:"))?;
    let kb: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kb * 1024)
}

#[cfg(test)]
mod tests {
    use super::Latencies;

    #[test]
    fn percentiles() {
        let mut l = Latencies::default();
        for i in 1..=100 {
            l.push_nanos(i * 1_000_000);
        }
        assert_eq!(l.percentile_ms(95.0), Some(95.0));
        assert_eq!(l.percentile_ms(100.0), Some(100.0));
        assert!(Latencies::default().percentile_ms(50.0).is_none());
    }
}
