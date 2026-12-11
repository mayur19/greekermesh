//! Drive the product admission controller through every scenario.

use super::gen;
use super::reference::{invariants, Reference};
use crate::{BarResult, Profile, SEED};
use gm_common::GmResult;
use gm_provider::{Action, Admission, Event};

/// Judge one scenario given the product's actions.
pub fn judge(sc: &gen::Scenario, got: &[Vec<Action>]) -> bool {
    let mut r = Reference::new(&sc.envelope, sc.start_minute);
    let want: Vec<Vec<Action>> = sc.events.iter().map(|e| r.on_event(e)).collect();
    want == got && invariants(&sc.envelope, sc.start_minute, &sc.events, got).is_none()
}

/// Feed every event to an admission implementation.
pub fn drive(sc: &gen::Scenario, mut f: impl FnMut(&Event) -> GmResult<Vec<Action>>) -> GmResult<Vec<Vec<Action>>> {
    sc.events.iter().map(&mut f).collect()
}

pub fn run(p: &Profile) -> GmResult<BarResult> {
    let total = p.limit_providers as u64 * p.scenarios_per_provider as u64;
    let mut res = BarResult::new("limits", p, total);
    for pv in 0..p.limit_providers {
        for s in 0..p.scenarios_per_provider {
            let sc = gen::scenario(SEED, pv, s, p.events_per_scenario);
            let got = Admission::new(&sc.envelope, sc.start_minute).and_then(|mut a| drive(&sc, |e| a.on_event(e)));
            match got {
                Ok(acts) => {
                    if judge(&sc, &acts) {
                        res.pass += 1;
                    }
                }
                Err(e) => {
                    res.block(&e);
                    return Ok(res);
                }
            }
        }
    }
    Ok(res)
}
