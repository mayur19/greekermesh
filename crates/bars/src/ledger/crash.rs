//! `ledger-crash`: cut the product at many points, restart, compare.
//!
//! The runner starts `gm ledger-child` with GM_CRASH_AT=k; the product
//! exits abruptly at its k-th durable write. A second child recovers and
//! finishes the slice. The final window digests must equal the reference
//! for the same slice, and the mock payout log must show no payout twice.

use super::gen::Shape;
use super::reference;
use crate::{BarResult, Profile, SEED};
use gm_common::GmResult;
use gm_ledger::Ledger;

/// The slice of the stream crash runs use: the first `crash_events` events
/// in windows of the same size as the full run.
pub fn slice_shape(p: &Profile) -> Shape {
    let full = Shape::of(p);
    Shape { events: p.crash_events, windows: p.crash_events.div_ceil(full.per_window()), ..full }
}

pub fn run(p: &Profile) -> GmResult<BarResult> {
    let mut res = BarResult::new("ledger-crash", p, p.crash_points);
    let sh = slice_shape(p);
    // Recovery is the feature under test; probe it before spawning children.
    if let Err(e) = Ledger::recover(&p.dir("ledger").join("crash-probe")) {
        res.block(&e);
        return Ok(res);
    }
    let want = reference::replay(SEED, &sh, sh.events);
    res.notes.push(format!("{} reference windows; crash children not wired yet (GM-457)", want.windows.len()));
    Ok(res)
}
