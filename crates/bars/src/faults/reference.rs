//! The judge for one fault scenario.

use super::gen::Scenario;
use super::DETECT_MS;
use crate::engine::agreement::Record;
use gm_pipeline::{FaultKind, FinalStatus, StreamOutcome};

pub fn must_complete(s: &Scenario) -> bool {
    s.spare_workers > 0
        || matches!(s.plan.kind, FaultKind::Slowdown | FaultKind::Reset | FaultKind::DropAfterBytes)
        || (s.plan.kind == FaultKind::Partition && s.plan.duration_ms < DETECT_MS)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Ok,
    Bad(&'static str),
}

pub fn judge(s: &Scenario, rec: &Record, request_id: u64, o: &StreamOutcome) -> Verdict {
    if o.usage.len() != 1 {
        return Verdict::Bad("there must be exactly one usage record");
    }
    let u = &o.usage[0];
    if u.request_id != request_id {
        return Verdict::Bad("usage record names another request");
    }
    if u.input_tokens as usize != rec.input.len() {
        return Verdict::Bad("billed input tokens differ from the request");
    }
    if u.output_tokens as usize != o.tokens.len() {
        return Verdict::Bad("billed output tokens differ from tokens delivered");
    }
    match &o.status {
        FinalStatus::Completed => {
            if !rec.tokens_ok(&o.tokens) {
                return Verdict::Bad("completed with tokens that differ from the reference");
            }
        }
        FinalStatus::Failed(_) => {
            if must_complete(s) {
                return Verdict::Bad("failed although recovery was possible");
            }
            if !rec.prefix_ok(&o.tokens) {
                return Verdict::Bad("streamed tokens are not a prefix of the reference");
            }
        }
    }
    Verdict::Ok
}
