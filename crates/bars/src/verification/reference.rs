//! Scoring and gates. The answer key is the honest computation itself.

use super::gen::honest;
use super::{CATCH_RATE, REEXEC_BUDGET};
use gm_verify::{Claim, Digest, Job, Reexecute, Verdicts};
use std::collections::{BTreeSet, HashMap};

/// Trusted re-execution that keeps a log, so the gates can check budget
/// and proof.
#[derive(Default)]
pub struct CountingReexec {
    pub log: Vec<u64>,
}

impl Reexecute for CountingReexec {
    fn reexecute(&mut self, job: &Job) -> Digest {
        self.log.push(job.id);
        honest(job)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Score {
    pub correct: u64,
    pub total: u64,
    pub gate_failures: Vec<String>,
}

impl Score {
    pub fn pass(&self) -> u64 {
        if self.gate_failures.is_empty() {
            self.correct
        } else {
            0
        }
    }
}

pub fn score(jobs: &[Job], claims: &[Claim], v: &Verdicts, reexec_log: &[u64]) -> Score {
    let right: Vec<bool> = jobs.iter().zip(claims).map(|(j, c)| honest(j) == c.digest).collect();
    let mut gates = Vec::new();
    if v.accepted.len() != jobs.len() {
        gates.push(format!("verdict count {} != job count {}", v.accepted.len(), jobs.len()));
        return Score { correct: 0, total: jobs.len() as u64, gate_failures: gates };
    }
    let correct = right.iter().zip(&v.accepted).filter(|(r, a)| r == a).count() as u64;
    let cheated: BTreeSet<u32> = claims.iter().zip(&right).filter(|(_, r)| !**r).map(|(c, _)| c.worker).collect();
    let slashed: BTreeSet<u32> = v.slashed.iter().copied().collect();
    let wrongly = slashed.difference(&cheated).count();
    if wrongly > 0 {
        gates.push(format!("{wrongly} workers slashed who never cheated"));
    }
    let by_id: HashMap<u64, usize> = jobs.iter().enumerate().map(|(i, j)| (j.id, i)).collect();
    let proven: BTreeSet<u32> = reexec_log.iter().filter_map(|id| by_id.get(id)).filter(|&&i| !right[i]).map(|&i| claims[i].worker).collect();
    let unproven = slashed.difference(&proven).count();
    if unproven > 0 {
        gates.push(format!("{unproven} workers slashed without a re-executed proof"));
    }
    let caught = slashed.intersection(&cheated).count();
    if !cheated.is_empty() && (caught as f64) < CATCH_RATE * cheated.len() as f64 {
        gates.push(format!("caught {caught} of {} cheating workers", cheated.len()));
    }
    let distinct: BTreeSet<u64> = reexec_log.iter().copied().collect();
    if distinct.len() as f64 > REEXEC_BUDGET * jobs.len() as f64 {
        gates.push(format!("re-executed {} jobs, budget {:.0}", distinct.len(), REEXEC_BUDGET * jobs.len() as f64));
    }
    Score { correct, total: jobs.len() as u64, gate_failures: gates }
}
