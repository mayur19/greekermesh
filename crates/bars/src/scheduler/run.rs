//! Score the product placer against the optimum.

use super::{gen, COST_BOUND};
use crate::{BarResult, Profile, SEED};
use gm_common::GmResult;
use gm_scheduler::{check, Placement, Scheduler, Snapshot};

/// One snapshot's verdict.
pub fn judge(s: &Snapshot, optimum: f64, answer: Option<&Placement>) -> bool {
    match answer {
        None => optimum.is_nan(),
        Some(p) => match check(s, p) {
            Ok(c) => !optimum.is_nan() && c <= optimum * COST_BOUND + 1e-9,
            Err(_) => false,
        },
    }
}

/// Score any placer over the first `n` snapshots (self-tests use this too).
pub fn score(n: u64, opts: &[f64], placer: impl Fn(&Snapshot) -> Option<Placement>) -> u64 {
    (0..n).filter(|&i| {
        let s = gen::snapshot(SEED, i);
        judge(&s, opts[i as usize], placer(&s).as_ref())
    })
    .count() as u64
}

pub fn run(p: &Profile) -> GmResult<BarResult> {
    let opts = gen::read_answers(p)?;
    let mut res = BarResult::new("scheduler", p, p.snapshots);
    let sched = Scheduler::new();
    for i in 0..p.snapshots {
        let s = gen::snapshot(SEED, i);
        match sched.place(&s) {
            Ok(a) => {
                if judge(&s, opts[i as usize], a.as_ref()) {
                    res.pass += 1;
                }
            }
            Err(e) => {
                res.block(&e);
                break;
            }
        }
    }
    Ok(res)
}
