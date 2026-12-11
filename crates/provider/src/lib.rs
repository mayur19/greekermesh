//! The provider daemon (docs/SPEC.md section 9).
//!
//! It runs on the volunteer's machine, holds their consent and resource
//! envelope, and admits or refuses work. The rules below are the
//! specification the limits bar checks; [`Admission`] is the pending
//! implementation (GM-205).
//!
//! Offers are refused, first match wins, when: participation is disabled;
//! an emergency stop is in force; work is paused or draining; the minute
//! is outside every schedule window; the owner asked for idle-only work and
//! the machine is busy; the price is below the owner's minimum; the job
//! count, threads, memory or disk would exceed the envelope.
//!
//! * Pause stops new work; running jobs carry on.
//! * Drain stops new work and kills running jobs that cannot finish within
//!   DRAIN_GRACE_MIN minutes; the rest carry on.
//! * Emergency stop and disable kill every running job at once.
//! * Resume leaves pause or drain. Enable leaves emergency stop or disable.

use gm_common::{GmError, GmResult};

pub const DRAIN_GRACE_MIN: u32 = 30;
pub const MINUTES_PER_WEEK: u32 = 7 * 24 * 60;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Envelope {
    pub threads: u32,
    pub ram_mb: u32,
    pub disk_mb: u32,
    pub max_jobs: u32,
    /// Allowed [start, end) minute-of-week ranges.
    pub windows: Vec<(u32, u32)>,
    pub idle_only: bool,
    pub min_price: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Offer { job: u32, threads: u32, ram_mb: u32, disk_mb: u32, price: u32, minutes: u32 },
    Tick { minute: u32, idle: bool },
    JobDone { job: u32 },
    Pause,
    Resume,
    Drain,
    EmergencyStop,
    Disable,
    Enable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Reason {
    Disabled,
    Stopped,
    Paused,
    Schedule,
    NotIdle,
    Price,
    Concurrency,
    Threads,
    Memory,
    Disk,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Accept(u32),
    Reject(u32, Reason),
    Kill(u32),
}

impl Envelope {
    pub fn in_window(&self, minute: u32) -> bool {
        let m = minute % MINUTES_PER_WEEK;
        self.windows.iter().any(|&(s, e)| m >= s && m < e)
    }
}

pub struct Admission;

impl Admission {
    pub fn new(_env: &Envelope, _start_minute: u32) -> GmResult<Admission> {
        Err(GmError::not_implemented("GM-205", "admission control within the provider envelope"))
    }

    /// Actions caused by one event, in order (kills sorted by job ID).
    pub fn on_event(&mut self, _e: &Event) -> GmResult<Vec<Action>> {
        Err(GmError::not_implemented("GM-205", "admission control within the provider envelope"))
    }
}

/// The long-running daemon process (GM-204).
pub fn run_daemon(_config: &std::path::Path) -> GmResult<()> {
    Err(GmError::not_implemented("GM-204", "provider daemon process with consent record"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_wrap_weekly() {
        let e = Envelope { threads: 1, ram_mb: 1, disk_mb: 1, max_jobs: 1, windows: vec![(60, 120)], idle_only: false, min_price: 0 };
        assert!(e.in_window(60));
        assert!(!e.in_window(120));
        assert!(e.in_window(MINUTES_PER_WEEK + 61));
    }
}
