//! Run the product verifier over the whole population.

use super::gen;
use super::reference::{score, CountingReexec};
use super::REEXEC_BUDGET;
use crate::{BarResult, Profile, SEED};
use gm_common::GmResult;

pub fn run(p: &Profile) -> GmResult<BarResult> {
    let (jobs, claims) = gen::claims(SEED, p.verify_jobs, p.verify_workers);
    let mut res = BarResult::new("verification", p, p.verify_jobs);
    let mut rx = CountingReexec::default();
    match gm_verify::verify_batch(&jobs, &claims, &mut rx, REEXEC_BUDGET) {
        Ok(v) => {
            let s = score(&jobs, &claims, &v, &rx.log);
            res.pass = s.pass();
            res.notes.extend(s.gate_failures);
        }
        Err(e) => res.block(&e),
    }
    Ok(res)
}
