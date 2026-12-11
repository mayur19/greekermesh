//! Fault scenarios, regenerated from the seed. They point into the
//! agreement answer key, so `gm gen agreement` must run first.

use crate::engine::agreement;
use crate::{Profile, SEED};
use gm_common::rng::Rng;
use gm_common::GmResult;
use gm_pipeline::{FaultKind, FaultPlan};

#[derive(Debug, Clone, PartialEq)]
pub struct Scenario {
    pub request: usize,
    pub plan: FaultPlan,
    pub spare_workers: u32,
}

pub const KINDS: [FaultKind; 5] = [FaultKind::Kill, FaultKind::Partition, FaultKind::Slowdown, FaultKind::Reset, FaultKind::DropAfterBytes];

pub fn scenario(seed: u64, i: u64, records: &[agreement::Record]) -> Scenario {
    let mut r = Rng::new(seed ^ 0x6661_756c_74).fork(i); // "fault"
    let request = r.below(records.len() as u64) as usize;
    let rec = &records[request];
    let kind = KINDS[r.below(KINDS.len() as u64) as usize];
    let plan = FaultPlan {
        kind,
        stage: r.below(rec.n_stages as u64) as u32,
        at_token: r.below(rec.max_new as u64) as u32,
        duration_ms: r.range(50, 5_000) as u32,
        bytes: r.range(1, 4_096) as u32,
    };
    Scenario { request, plan, spare_workers: if r.chance(80) { 1 } else { 0 } }
}

pub fn generate(p: &Profile) -> GmResult<()> {
    let records = agreement::read(p)?;
    let mut must = 0;
    for i in 0..p.faults {
        if super::reference::must_complete(&scenario(SEED, i, &records)) {
            must += 1;
        }
    }
    println!("faults: {} scenarios over {} agreement requests, {} must complete", p.faults, records.len(), must);
    Ok(())
}
