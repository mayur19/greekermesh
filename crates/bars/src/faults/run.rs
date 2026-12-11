//! Drive the product cluster through every scenario.

use super::gen;
use super::reference::{judge, Verdict};
use crate::engine::agreement;
use crate::{BarResult, Profile, SEED};
use gm_common::GmResult;
use gm_pipeline::{ClusterSpec, LocalCluster};

pub fn run(p: &Profile) -> GmResult<BarResult> {
    let records = agreement::read(p)?;
    let mut res = BarResult::new("faults", p, p.faults);
    res.notes.push("local worker processes, not a physical multi-machine result (ENV-012)".into());
    for i in 0..p.faults {
        let s = gen::scenario(SEED, i, &records);
        let rec = &records[s.request];
        let spec = ClusterSpec { networks_dir: p.networks_dir(), net: rec.net, boundaries: rec.boundaries(), spare_workers: s.spare_workers, proxy: Some("127.0.0.1:0".into()) };
        let outcome = LocalCluster::launch(&spec).and_then(|mut c| {
            let o = c.generate_with_fault(i, &rec.input, rec.max_new, &s.plan);
            let _ = c.shutdown();
            o
        });
        match outcome {
            Ok(o) => {
                if judge(&s, rec, i, &o) == Verdict::Ok {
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
