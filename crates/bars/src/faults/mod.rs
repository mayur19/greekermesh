//! Bar 3: fault recovery.
//!
//! Each scenario takes one request from the agreement answer key, runs it
//! on a local cluster with a fault injected through the network-fault proxy
//! (kill, partition, slowdown, reset, drop after N bytes) at a chosen output
//! token, and judges what the consumer saw and what was billed:
//!
//! * The request must complete with the reference tokens when recovery is
//!   always possible: slowdowns, resets, dropped connections, partitions
//!   shorter than DETECT_MS, or any fault when a spare worker exists.
//! * Otherwise it may complete, or fail explicitly with the tokens streamed
//!   so far being an exact prefix of the reference.
//! * Either way: no token is streamed twice or skipped, exactly one usage
//!   record is written, and it bills only the tokens actually delivered.
//!
//! Local worker processes are not physical machines (ENV-012).

pub mod gen;
pub mod reference;
pub mod run;

/// Failure-detection timeout: shorter partitions must be ridden out.
pub const DETECT_MS: u32 = 2_000;
