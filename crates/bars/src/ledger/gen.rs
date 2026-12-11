//! Metering events, regenerated from the seed. The reference decisions and
//! window digests are written to disk.

use crate::io;
use crate::{Profile, SEED};
use gm_common::rng::Rng;
use gm_common::GmResult;
use gm_ledger::{ConsumerTerms, Event, EventBody, Usage};

pub const TAG_DECISIONS: &[u8; 8] = b"GMLEDGD1";
pub const TAG_WINDOWS: &[u8; 8] = b"GMLEDGW1";

#[derive(Debug, Clone, Copy)]
pub struct Shape {
    pub events: u64,
    pub windows: u64,
    pub consumers: u32,
    pub providers: u32,
}

impl Shape {
    pub fn of(p: &Profile) -> Shape {
        Shape { events: p.ledger_events, windows: p.ledger_windows, consumers: p.consumers, providers: p.providers }
    }

    pub fn per_window(&self) -> u64 {
        self.events.div_ceil(self.windows)
    }

    pub fn window_of(&self, i: u64) -> u32 {
        (i / self.per_window()) as u32
    }
}

/// Starting balances scale with the events each consumer will send, so
/// that roughly a fifth of usage is refused for funds at any scale.
pub fn terms(seed: u64, sh: &Shape) -> Vec<ConsumerTerms> {
    let consumers = sh.consumers;
    let per_consumer = (sh.events / sh.consumers.max(1) as u64).max(1) as i64;
    (0..consumers)
        .map(|c| {
            let mut r = Rng::new(seed ^ 0x7465_726d).fork(c as u64); // "term"
            ConsumerTerms { initial_balance: r.range(500, 20_000) as i64 * per_consumer, window_limit: r.range(50_000, 1_000_000) as i64 }
        })
        .collect()
}

fn base_usage(seed: u64, i: u64, sh: &Shape) -> Usage {
    let mut r = Rng::new(seed ^ 0x7573_6167_65).fork(i); // "usage"
    let consumer = r.below(sh.consumers as u64) as u32;
    let n = r.range(1, 4.min(sh.providers as u64)) as usize;
    let mut providers: Vec<(u32, u32)> = Vec::with_capacity(n);
    while providers.len() < n {
        let pid = r.below(sh.providers as u64) as u32;
        if providers.iter().all(|(q, _)| *q != pid) {
            providers.push((pid, r.range(1, 8) as u32));
        }
    }
    Usage {
        event_id: i,
        request_id: i,
        consumer,
        providers,
        input_tokens: r.range(1, 2_000) as u32,
        output_tokens: r.range(1, 500) as u32,
        price_in: r.range(1, 20) as i64,
        price_out: r.range(5, 60) as i64,
    }
}

/// Event `i`. Kinds per thousand: 10 duplicate retransmissions, 5 replayed
/// request IDs, 3 refunds, 5 top-ups, the rest fresh usage.
pub fn event(seed: u64, i: u64, sh: &Shape) -> Event {
    let window = sh.window_of(i);
    let mut r = Rng::new(seed ^ 0x6576_656e_74).fork(i); // "event"
    let k = r.below(1_000);
    let back = |r: &mut Rng| i - 1 - r.below(i.min(1_000));
    if k < 10 && i > 0 {
        let j = back(&mut r);
        let orig = event(seed, j, sh);
        return Event { event_id: orig.event_id, window, body: orig.body };
    }
    if k < 15 && i > 0 {
        let j = back(&mut r);
        let mut u = base_usage(seed, i, sh);
        u.request_id = j;
        return Event { event_id: i, window, body: EventBody::Usage(u) };
    }
    let window_start = window as u64 * sh.per_window();
    if k < 18 && i > window_start {
        let j = window_start + r.below(i - window_start);
        return Event { event_id: i, window, body: EventBody::Refund { request_id: j } };
    }
    if k < 23 {
        let consumer = r.below(sh.consumers as u64) as u32;
        return Event { event_id: i, window, body: EventBody::Topup { consumer, amount: r.range(100_000, 2_000_000) as i64 } };
    }
    Event { event_id: i, window, body: EventBody::Usage(base_usage(seed, i, sh)) }
}

pub fn decisions_path(p: &Profile) -> std::path::PathBuf {
    p.dir("ledger").join("decisions.bin")
}

pub fn windows_path(p: &Profile) -> std::path::PathBuf {
    p.dir("ledger").join("windows.bin")
}

pub fn generate(p: &Profile) -> GmResult<()> {
    let sh = Shape::of(p);
    let out = super::reference::replay(SEED, &sh, sh.events);
    io::write_answers(&decisions_path(p), TAG_DECISIONS, sh.events, SEED, &out.decisions)?;
    let body: Vec<u8> = out.windows.iter().flat_map(|w| w.digest.iter().copied().chain(w.settled_total.to_le_bytes())).collect();
    io::write_answers(&windows_path(p), TAG_WINDOWS, out.windows.len() as u64, SEED, &body)?;
    let mut counts = [0u64; 8];
    for d in &out.decisions {
        counts[*d as usize] += 1;
    }
    println!(
        "ledger: {} events in {} windows; accepted {}, duplicate {}, replay {}, insufficient {}, over limit {}, refunded {}, refund rejected {}, top-ups {}",
        sh.events, out.windows.len(), counts[0], counts[1], counts[2], counts[3], counts[4], counts[5], counts[6], counts[7]
    );
    Ok(())
}
