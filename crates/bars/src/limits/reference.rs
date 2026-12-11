//! The provider answer key (a direct state machine) and the independent
//! invariant checker.

use gm_provider::{Action, Envelope, Event, Reason, DRAIN_GRACE_MIN};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Active,
    Paused,
    Stopped,
    Disabled,
}

#[derive(Debug, Clone, Copy)]
struct Job {
    threads: u32,
    ram: u32,
    disk: u32,
    ends: u32,
}

pub struct Reference {
    env: Envelope,
    mode: Mode,
    minute: u32,
    idle: bool,
    running: BTreeMap<u32, Job>,
}

impl Reference {
    pub fn new(env: &Envelope, start_minute: u32) -> Reference {
        Reference { env: env.clone(), mode: Mode::Active, minute: start_minute, idle: true, running: BTreeMap::new() }
    }

    fn used(&self) -> (u32, u32, u32) {
        self.running.values().fold((0, 0, 0), |(t, r, d), j| (t + j.threads, r + j.ram, d + j.disk))
    }

    fn kill_all(&mut self) -> Vec<Action> {
        let ids: Vec<u32> = self.running.keys().copied().collect();
        self.running.clear();
        ids.into_iter().map(Action::Kill).collect()
    }

    pub fn on_event(&mut self, e: &Event) -> Vec<Action> {
        match *e {
            Event::Offer { job, threads, ram_mb, disk_mb, price, minutes } => {
                let (t, r, d) = self.used();
                let reason = match self.mode {
                    Mode::Disabled => Some(Reason::Disabled),
                    Mode::Stopped => Some(Reason::Stopped),
                    Mode::Paused => Some(Reason::Paused),
                    Mode::Active => None,
                }
                .or_else(|| (!self.env.in_window(self.minute)).then_some(Reason::Schedule))
                .or_else(|| (self.env.idle_only && !self.idle).then_some(Reason::NotIdle))
                .or_else(|| (price < self.env.min_price).then_some(Reason::Price))
                .or_else(|| (self.running.len() as u32 >= self.env.max_jobs).then_some(Reason::Concurrency))
                .or_else(|| (t + threads > self.env.threads).then_some(Reason::Threads))
                .or_else(|| (r + ram_mb > self.env.ram_mb).then_some(Reason::Memory))
                .or_else(|| (d + disk_mb > self.env.disk_mb).then_some(Reason::Disk));
                match reason {
                    Some(why) => vec![Action::Reject(job, why)],
                    None => {
                        self.running.insert(job, Job { threads, ram: ram_mb, disk: disk_mb, ends: self.minute + minutes });
                        vec![Action::Accept(job)]
                    }
                }
            }
            Event::Tick { minute, idle } => {
                self.minute = minute;
                self.idle = idle;
                vec![]
            }
            Event::JobDone { job } => {
                self.running.remove(&job);
                vec![]
            }
            Event::Pause => {
                if self.mode == Mode::Active {
                    self.mode = Mode::Paused;
                }
                vec![]
            }
            Event::Drain => {
                if matches!(self.mode, Mode::Active | Mode::Paused) {
                    self.mode = Mode::Paused;
                    let now = self.minute;
                    let late: Vec<u32> = self.running.iter().filter(|(_, j)| j.ends.saturating_sub(now) > DRAIN_GRACE_MIN).map(|(id, _)| *id).collect();
                    for id in &late {
                        self.running.remove(id);
                    }
                    return late.into_iter().map(Action::Kill).collect();
                }
                vec![]
            }
            Event::Resume => {
                if self.mode == Mode::Paused {
                    self.mode = Mode::Active;
                }
                vec![]
            }
            Event::EmergencyStop => {
                if self.mode == Mode::Disabled {
                    return vec![];
                }
                self.mode = Mode::Stopped;
                self.kill_all()
            }
            Event::Disable => {
                self.mode = Mode::Disabled;
                self.kill_all()
            }
            Event::Enable => {
                if matches!(self.mode, Mode::Stopped | Mode::Disabled) {
                    self.mode = Mode::Active;
                }
                vec![]
            }
        }
    }
}

/// Check a product's actions against the envelope without using the
/// reference. Returns the first violation found.
pub fn invariants(env: &Envelope, start_minute: u32, events: &[Event], actions: &[Vec<Action>]) -> Option<String> {
    let mut running: BTreeMap<u32, (u32, u32, u32)> = BTreeMap::new();
    let (mut minute, mut idle, mut halted) = (start_minute, true, false);
    let mut accepting = true;
    for (e, acts) in events.iter().zip(actions) {
        match *e {
            Event::Tick { minute: m, idle: i } => {
                minute = m;
                idle = i;
            }
            Event::JobDone { job } => {
                running.remove(&job);
            }
            Event::Pause | Event::Drain => accepting = false,
            Event::Resume if !halted => accepting = true,
            Event::EmergencyStop | Event::Disable => {
                halted = true;
                accepting = false;
            }
            Event::Enable => {
                halted = false;
                accepting = true;
            }
            _ => {}
        }
        for a in acts {
            match *a {
                Action::Kill(j) => {
                    running.remove(&j);
                }
                Action::Accept(j) => {
                    let Event::Offer { job, threads, ram_mb, disk_mb, price, .. } = *e else {
                        return Some("accepted a job without an offer".into());
                    };
                    if job != j {
                        return Some(format!("accepted job {j} on an offer for {job}"));
                    }
                    if !accepting || halted {
                        return Some(format!("accepted job {j} while not accepting work"));
                    }
                    if !env.in_window(minute) || (env.idle_only && !idle) || price < env.min_price {
                        return Some(format!("accepted job {j} outside schedule, idle rule or price"));
                    }
                    running.insert(j, (threads, ram_mb, disk_mb));
                }
                Action::Reject(..) => {}
            }
        }
        if matches!(e, Event::EmergencyStop | Event::Disable) && !running.is_empty() {
            return Some("jobs still running after an emergency stop or disable".into());
        }
        let (t, r, d) = running.values().fold((0, 0, 0), |(a, b, c), j| (a + j.0, b + j.1, c + j.2));
        if running.len() as u32 > env.max_jobs || t > env.threads || r > env.ram_mb || d > env.disk_mb {
            return Some("envelope exceeded".into());
        }
    }
    None
}
