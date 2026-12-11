//! Bar 2: scheduler and placement.
//!
//! A million generated snapshots (2-6 candidate nodes, 4-16 layer blocks,
//! mixed consent, schedules, pauses, prices, memory and link latencies).
//! The answer key is an exact dynamic program over (nodes used, last node,
//! blocks covered). A product answer passes when it is feasible and within
//! COST_BOUND of the optimum, or when it says "no placement" and none
//! exists. An infeasible placement always fails, whatever its cost.

pub mod gen;
pub mod reference;
pub mod run;

/// A placement may cost at most this much more than the optimum.
pub const COST_BOUND: f64 = 1.05;
