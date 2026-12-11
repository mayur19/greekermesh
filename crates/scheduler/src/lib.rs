//! Scheduling and shard placement (docs/SPEC.md section 11).
//!
//! A placement splits a network's layers into contiguous ranges, one per
//! provider node, in pipeline order. The rules in [`rules`] are done and
//! are shared by the product and the bar: which nodes may be used at all,
//! how much memory a range needs, and what a placement costs. The placer
//! itself is pending (GM-302).

pub mod rules;

use gm_common::{GmError, GmResult};
pub use rules::{check, objective, Node, Placement, Snapshot, Stage, Violation};

/// The product placer.
pub struct Scheduler;

impl Scheduler {
    pub fn new() -> Scheduler {
        Scheduler
    }

    /// Best placement for this snapshot, or `None` when no feasible
    /// placement exists. Must never return an infeasible placement.
    pub fn place(&self, _s: &Snapshot) -> GmResult<Option<Placement>> {
        Err(GmError::not_implemented("GM-302", "product shard placer"))
    }
}

impl Default for Scheduler {
    fn default() -> Self {
        Scheduler::new()
    }
}
