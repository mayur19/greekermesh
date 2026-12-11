//! Verified computation and fraud handling (docs/SPEC.md section 13).
//!
//! Workers return a digest of each job's output. The verifier re-executes a
//! sample of jobs on trusted capacity (or on a second, unrelated provider),
//! within a compute budget, and decides which results to accept and which
//! workers to slash. It must never slash a worker without a re-executed
//! result that proves a wrong answer. Pending: GM-401 to GM-412.

use gm_common::{GmError, GmResult};

pub type Digest = [u8; 16];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    pub id: u64,
    pub worker: u32,
    pub input_seed: u64,
    pub layers: u8,
    /// Fresh per job, so a replayed result for another job cannot match.
    pub nonce: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Claim {
    pub job: u64,
    pub worker: u32,
    pub digest: Digest,
}

/// Trusted re-execution. Every call counts against the budget.
pub trait Reexecute {
    fn reexecute(&mut self, job: &Job) -> Digest;
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Verdicts {
    /// One entry per job, in input order.
    pub accepted: Vec<bool>,
    /// Workers found cheating, with proof.
    pub slashed: Vec<u32>,
}

/// Decide a batch. `budget` is the largest fraction of jobs that may be
/// re-executed.
pub fn verify_batch(_jobs: &[Job], _claims: &[Claim], _reexec: &mut dyn Reexecute, _budget: f64) -> GmResult<Verdicts> {
    Err(GmError::not_implemented("GM-401", "spot re-execution verifier with a compute budget"))
}
