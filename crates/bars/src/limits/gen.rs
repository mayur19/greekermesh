//! Provider envelopes and event timelines, regenerated from the seed.

use crate::Profile;
use gm_common::rng::Rng;
use gm_common::GmResult;
use gm_provider::{Envelope, Event, MINUTES_PER_WEEK};

#[derive(Debug, Clone)]
pub struct Scenario {
    pub envelope: Envelope,
    pub start_minute: u32,
    pub events: Vec<Event>,
}

pub fn envelope(seed: u64, provider: u32) -> Envelope {
    let mut r = Rng::new(seed ^ 0x656e_7665).fork(provider as u64); // "enve"
    let nw = r.range(1, 4);
    let mut windows: Vec<(u32, u32)> = (0..nw)
        .map(|_| {
            let s = r.below(MINUTES_PER_WEEK as u64) as u32;
            let len = r.range(60, 3 * 24 * 60) as u32;
            (s, (s + len).min(MINUTES_PER_WEEK))
        })
        .collect();
    windows.sort_unstable();
    Envelope {
        threads: r.range(1, 16) as u32,
        ram_mb: r.range(2, 64) as u32 * 512,
        disk_mb: r.range(2_048, 200_000) as u32,
        max_jobs: r.range(1, 8) as u32,
        windows,
        idle_only: r.chance(30),
        min_price: r.range(1, 40) as u32,
    }
}

pub fn scenario(seed: u64, provider: u32, s: u32, events: u32) -> Scenario {
    let env = envelope(seed, provider);
    let mut r = Rng::new(seed ^ 0x7363_656e).fork(provider as u64 * 1_000 + s as u64); // "scen"
    // Start inside a window most of the time so offers are interesting.
    let start_minute = if r.chance(80) {
        let (a, b) = env.windows[r.below(env.windows.len() as u64) as usize];
        a + r.below((b - a).max(1) as u64) as u32
    } else {
        r.below(MINUTES_PER_WEEK as u64) as u32
    };
    let mut minute = start_minute;
    let mut next_job = 0u32;
    let mut evs = Vec::with_capacity(events as usize);
    for _ in 0..events {
        let k = r.below(1_000);
        let e = if k < 500 {
            let e = Event::Offer {
                job: next_job,
                threads: r.range(1, 8) as u32,
                ram_mb: r.range(256, 8_192) as u32,
                disk_mb: r.range(100, 20_000) as u32,
                price: r.range(1, 60) as u32,
                minutes: r.range(5, 240) as u32,
            };
            next_job += 1;
            e
        } else if k < 700 {
            minute += r.range(1, 120) as u32;
            Event::Tick { minute, idle: r.chance(60) }
        } else if k < 850 {
            Event::JobDone { job: r.below(next_job.max(1) as u64) as u32 }
        } else if k < 880 {
            Event::Pause
        } else if k < 920 {
            Event::Resume
        } else if k < 940 {
            Event::Drain
        } else if k < 955 {
            Event::EmergencyStop
        } else if k < 970 {
            Event::Disable
        } else {
            Event::Enable
        };
        evs.push(e);
    }
    Scenario { envelope: env, start_minute, events: evs }
}

pub fn generate(p: &Profile) -> GmResult<()> {
    let total = p.limit_providers as u64 * p.scenarios_per_provider as u64;
    println!("limits: {} providers x {} scenarios = {} scenarios of {} events (regenerated from the seed)", p.limit_providers, p.scenarios_per_provider, total, p.events_per_scenario);
    Ok(())
}
