//! The credits ledger: consumer billing and provider earnings (docs/SPEC.md
//! section 14). Development mode uses simulated credits only (ENV-010).
//!
//! Done here (GM-451): the event and decision types and the money rules,
//! written down as code so the product and the bar's reference share them:
//!
//! * Amounts are integer micro-credits. No floating point touches money.
//! * `charge = input_tokens * price_in + output_tokens * price_out`.
//! * The platform fee is `charge * FEE_BPS / 10_000`, rounded down.
//! * The rest is split between the providers by layer share with the
//!   largest-remainder rule: everyone gets the floor of their exact share,
//!   then the leftover micro-credits go one each to the largest fractional
//!   parts, ties to the lower provider ID.
//! * Decisions are checked in this order: duplicate event ID, replayed
//!   request ID, consumer's per-window spending limit, consumer balance.
//! * A refund is accepted only for an accepted, not yet refunded request
//!   whose window is still open, and reverses its postings exactly.
//! * When a window closes, every provider whose pending earnings reach
//!   MIN_PAYOUT has them moved to settled; smaller amounts carry over.
//!
//! The ledger itself (durable, double-entry, crash-safe) is pending:
//! GM-453 to GM-465.

use gm_common::{sha256, GmError, GmResult};

pub const FEE_BPS: i64 = 1_000;
pub const MIN_PAYOUT: i64 = 1_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Usage {
    pub event_id: u64,
    pub request_id: u64,
    pub consumer: u32,
    /// (provider, layer share), provider IDs distinct.
    pub providers: Vec<(u32, u32)>,
    pub input_tokens: u32,
    pub output_tokens: u32,
    pub price_in: i64,
    pub price_out: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EventBody {
    Usage(Usage),
    Refund { request_id: u64 },
    Topup { consumer: u32, amount: i64 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    pub event_id: u64,
    pub window: u32,
    pub body: EventBody,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Decision {
    Accepted = 0,
    Duplicate = 1,
    Replay = 2,
    Insufficient = 3,
    OverLimit = 4,
    Refunded = 5,
    RefundRejected = 6,
    ToppedUp = 7,
}

impl Decision {
    pub fn from_u8(v: u8) -> Option<Decision> {
        use Decision::*;
        Some(match v {
            0 => Accepted,
            1 => Duplicate,
            2 => Replay,
            3 => Insufficient,
            4 => OverLimit,
            5 => Refunded,
            6 => RefundRejected,
            7 => ToppedUp,
            _ => return None,
        })
    }
}

/// Starting balance and per-window spending limit of each consumer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConsumerTerms {
    pub initial_balance: i64,
    pub window_limit: i64,
}

pub fn charge(u: &Usage) -> i64 {
    u.input_tokens as i64 * u.price_in + u.output_tokens as i64 * u.price_out
}

pub fn fee(charge: i64) -> i64 {
    charge * FEE_BPS / 10_000
}

/// Largest-remainder split of `pool` by share. Returns amounts in the same
/// order as `shares`.
pub fn split(pool: i64, shares: &[(u32, u32)]) -> Vec<i64> {
    let total: i64 = shares.iter().map(|s| s.1 as i64).sum();
    if total == 0 {
        return vec![0; shares.len()];
    }
    let mut out: Vec<i64> = shares.iter().map(|s| pool * s.1 as i64 / total).collect();
    let mut left = pool - out.iter().sum::<i64>();
    let mut order: Vec<usize> = (0..shares.len()).collect();
    // Larger remainder first; ties to the lower provider ID.
    order.sort_by(|&a, &b| {
        let ra = pool * shares[a].1 as i64 % total;
        let rb = pool * shares[b].1 as i64 % total;
        rb.cmp(&ra).then(shares[a].0.cmp(&shares[b].0))
    });
    for &i in order.iter().cycle() {
        if left == 0 {
            break;
        }
        out[i] += 1;
        left -= 1;
    }
    out
}

/// The state digest a window report carries: every consumer balance, then
/// every provider's pending and settled earnings, then the platform total,
/// as little-endian i64 values in ID order.
pub fn window_digest(consumers: &[i64], pending: &[i64], settled: &[i64], platform: i64) -> [u8; 32] {
    let mut h = sha256::Sha256::new();
    for v in consumers.iter().chain(pending).chain(settled) {
        h.update(&v.to_le_bytes());
    }
    h.update(&platform.to_le_bytes());
    h.finish()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowReport {
    pub window: u32,
    pub digest: [u8; 32],
    pub settled_total: i64,
}

pub struct Ledger;

impl Ledger {
    pub fn open(_dir: &std::path::Path, _consumers: &[ConsumerTerms], _providers: u32) -> GmResult<Ledger> {
        Err(GmError::not_implemented("GM-453", "double-entry credits ledger"))
    }

    pub fn ingest(&mut self, _e: &Event) -> GmResult<Decision> {
        Err(GmError::not_implemented("GM-453", "double-entry credits ledger"))
    }

    pub fn close_window(&mut self, _window: u32) -> GmResult<WindowReport> {
        Err(GmError::not_implemented("GM-456", "settlement windows"))
    }

    /// Reopen after a crash and continue from the last durable event
    /// (GM-457).
    pub fn recover(_dir: &std::path::Path) -> GmResult<(Ledger, u64)> {
        Err(GmError::not_implemented("GM-457", "crash-safe settlement"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_is_exact_and_fair() {
        assert_eq!(split(10, &[(1, 1), (2, 1), (3, 1)]), vec![4, 3, 3]);
        assert_eq!(split(10, &[(3, 1), (2, 1), (1, 1)]), vec![3, 3, 4]);
        assert_eq!(split(7, &[(5, 2), (9, 5)]), vec![2, 5]);
        assert_eq!(split(0, &[(1, 3)]), vec![0]);
        for pool in [1i64, 99, 1_000_003] {
            let s = split(pool, &[(4, 3), (1, 7), (8, 1), (2, 2)]);
            assert_eq!(s.iter().sum::<i64>(), pool);
        }
    }

    #[test]
    fn money_rules() {
        let u = Usage { event_id: 1, request_id: 1, consumer: 0, providers: vec![(0, 1)], input_tokens: 10, output_tokens: 3, price_in: 2, price_out: 7 };
        assert_eq!(charge(&u), 41);
        assert_eq!(fee(41), 4);
        assert_eq!(fee(9), 0);
    }
}
