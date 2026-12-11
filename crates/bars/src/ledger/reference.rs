//! The ledger answer key: the money rules applied with arrays and bitsets.
//! Deliberately straightforward; correctness over speed.

use super::gen::{event, terms, Shape};
use gm_ledger::{charge, fee, split, window_digest, EventBody, Usage, WindowReport, MIN_PAYOUT};
use std::collections::HashMap;

pub struct Replay {
    pub decisions: Vec<u8>,
    pub windows: Vec<WindowReport>,
}

struct Bits(Vec<u64>);

impl Bits {
    fn new(n: u64) -> Bits {
        Bits(vec![0; n.div_ceil(64) as usize])
    }
    fn get(&self, i: u64) -> bool {
        self.0[(i / 64) as usize] >> (i % 64) & 1 == 1
    }
    fn set(&mut self, i: u64) {
        self.0[(i / 64) as usize] |= 1 << (i % 64);
    }
}

/// Deliberate bugs, used only by self-tests to show the digests catch them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Planted {
    None,
    AcceptDuplicates,
    FeeRoundsUp,
    FloorOnlySplit,
}

pub struct State {
    pub planted: Planted,
    pub balance: Vec<i64>,
    pub spent: Vec<i64>,
    pub limit: Vec<i64>,
    pub pending: Vec<i64>,
    pub settled: Vec<i64>,
    pub platform: i64,
    seen: Bits,
    accepted: Bits,
    refunded: Bits,
    /// Accepted usage in the open window, by request ID, for refunds.
    open: HashMap<u64, Usage>,
}

impl State {
    pub fn new(seed: u64, sh: &Shape) -> State {
        let t = terms(seed, sh);
        State {
            planted: Planted::None,
            balance: t.iter().map(|c| c.initial_balance).collect(),
            spent: vec![0; sh.consumers as usize],
            limit: t.iter().map(|c| c.window_limit).collect(),
            pending: vec![0; sh.providers as usize],
            settled: vec![0; sh.providers as usize],
            platform: 0,
            seen: Bits::new(sh.events),
            accepted: Bits::new(sh.events),
            refunded: Bits::new(sh.events),
            open: HashMap::new(),
        }
    }

    fn post(&mut self, u: &Usage, sign: i64) {
        let c = charge(u);
        let mut f = fee(c);
        if self.planted == Planted::FeeRoundsUp && f * 10_000 != c * gm_ledger::FEE_BPS {
            f += 1;
        }
        self.balance[u.consumer as usize] -= sign * c;
        self.platform += sign * f;
        let mut shares = split(c - f, &u.providers);
        if self.planted == Planted::FloorOnlySplit {
            let total: i64 = u.providers.iter().map(|p| p.1 as i64).sum();
            shares = u.providers.iter().map(|p| (c - f) * p.1 as i64 / total).collect();
            self.platform += sign * ((c - f) - shares.iter().sum::<i64>());
        }
        for ((pid, _), amt) in u.providers.iter().zip(shares) {
            self.pending[*pid as usize] += sign * amt;
        }
    }

    pub fn apply(&mut self, e: &gm_ledger::Event) -> u8 {
        if self.seen.get(e.event_id) && self.planted != Planted::AcceptDuplicates {
            return 1;
        }
        self.seen.set(e.event_id);
        match &e.body {
            EventBody::Usage(u) => {
                if self.accepted.get(u.request_id) && self.planted != Planted::AcceptDuplicates {
                    return 2;
                }
                let c = charge(u);
                let who = u.consumer as usize;
                if self.spent[who] + c > self.limit[who] {
                    return 4;
                }
                if self.balance[who] < c {
                    return 3;
                }
                self.spent[who] += c;
                self.post(u, 1);
                self.accepted.set(u.request_id);
                self.open.insert(u.request_id, u.clone());
                0
            }
            EventBody::Refund { request_id } => {
                if self.refunded.get(*request_id) {
                    return 6;
                }
                match self.open.get(request_id).cloned() {
                    Some(u) => {
                        self.post(&u, -1);
                        self.refunded.set(*request_id);
                        5
                    }
                    None => 6,
                }
            }
            EventBody::Topup { consumer, amount } => {
                self.balance[*consumer as usize] += amount;
                7
            }
        }
    }

    pub fn close_window(&mut self, window: u32) -> WindowReport {
        let mut settled_total = 0;
        for (p, s) in self.pending.iter_mut().zip(self.settled.iter_mut()) {
            if *p >= MIN_PAYOUT {
                *s += *p;
                settled_total += *p;
                *p = 0;
            }
        }
        self.spent.iter_mut().for_each(|s| *s = 0);
        self.open.clear();
        WindowReport { window, digest: window_digest(&self.balance, &self.pending, &self.settled, self.platform), settled_total }
    }
}

/// Apply the first `n` events, closing each window after its last event.
pub fn replay(seed: u64, sh: &Shape, n: u64) -> Replay {
    replay_with(seed, sh, n, Planted::None)
}

pub fn replay_with(seed: u64, sh: &Shape, n: u64, planted: Planted) -> Replay {
    let mut st = State::new(seed, sh);
    st.planted = planted;
    let mut decisions = Vec::with_capacity(n as usize);
    let mut windows = Vec::new();
    for i in 0..n {
        let e = event(seed, i, sh);
        decisions.push(st.apply(&e));
        let last_of_window = i + 1 == n || sh.window_of(i + 1) != e.window;
        if last_of_window {
            windows.push(st.close_window(e.window));
        }
    }
    Replay { decisions, windows }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn books_balance() {
        let sh = Shape { events: 20_000, windows: 4, consumers: 50, providers: 20 };
        let seed = 9;
        let mut st = State::new(seed, &sh);
        let initial: i64 = st.balance.iter().sum();
        let mut topups = 0;
        for i in 0..sh.events {
            let e = event(seed, i, &sh);
            if st.apply(&e) == 7 {
                if let EventBody::Topup { amount, .. } = e.body {
                    topups += amount;
                }
            }
        }
        // Money is only moved, never created: what consumers lost went to
        // providers and the platform.
        let consumers: i64 = st.balance.iter().sum();
        let providers: i64 = st.pending.iter().chain(&st.settled).sum();
        assert_eq!(initial + topups - consumers, providers + st.platform);
        assert!(st.balance.iter().all(|b| *b >= 0));
    }

    #[test]
    fn deterministic() {
        let sh = Shape { events: 5_000, windows: 2, consumers: 30, providers: 10 };
        let a = replay(1, &sh, sh.events);
        let b = replay(1, &sh, sh.events);
        assert_eq!(a.decisions, b.decisions);
        assert_eq!(a.windows, b.windows);
        assert!(a.decisions.contains(&1) && a.decisions.contains(&2) && a.decisions.contains(&5) && a.decisions.contains(&7));
    }
}
