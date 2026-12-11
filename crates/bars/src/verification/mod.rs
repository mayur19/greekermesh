//! Bar 4: verified computation.
//!
//! A population of workers runs small deterministic jobs (integer layer
//! stacks, exact on every machine) and returns output digests. A seeded
//! fraction of workers cheat on some of their jobs, four ways: random
//! output, a skipped layer, a replayed result from an earlier job, or the
//! untouched input. The product verifier may re-execute at most
//! REEXEC_BUDGET of the jobs.
//!
//! A job is judged correct when the verifier accepts a right result or
//! rejects a wrong one. The bar's score counts correct jobs, but drops to
//! zero if any gate fails:
//!
//! * no worker that never cheated is slashed;
//! * every slashed worker has a re-executed job that proves a wrong result;
//! * at least CATCH_RATE of the workers who cheated are slashed;
//! * re-executions stay within the budget.

pub mod gen;
pub mod reference;
pub mod run;

pub const REEXEC_BUDGET: f64 = 0.12;
pub const CATCH_RATE: f64 = 0.95;
