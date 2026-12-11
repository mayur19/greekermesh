//! Bar 5: the credits ledger, and its crash points.
//!
//! Ten million metering events across 500 settlement windows: usage from
//! thousands of consumers served by up to four providers each, plus
//! retransmitted duplicates, replayed request IDs, refunds and top-ups.
//! The answer key applies the money rules in `gm_ledger` with plain arrays
//! and bitsets. An event passes when the product's decision matches and the
//! digest of every balance at the close of its window matches.
//!
//! `ledger-crash` cuts the product at 2,000 points during ingestion and
//! settlement of the first windows, restarts it, and requires the final
//! balances to equal the reference with no payout made twice.

pub mod crash;
pub mod gen;
pub mod reference;
pub mod run;
