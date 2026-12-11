//! Usage metering (docs/SPEC.md section 14.1).
//!
//! The coordinator writes exactly one usage record per finished or failed
//! request: who asked, which providers served which layers, and how many
//! input and output tokens were processed. Records are idempotent by
//! request ID so retries and recoveries never bill twice. Pending (GM-452).

use gm_common::{GmError, GmResult};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsageRecord {
    pub event_id: u64,
    pub request_id: u64,
    pub consumer: u32,
    /// (provider, number of layers it ran)
    pub providers: Vec<(u32, u32)>,
    pub input_tokens: u32,
    pub output_tokens: u32,
    pub network: String,
}

pub struct Meter;

impl Meter {
    pub fn open(_dir: &std::path::Path) -> GmResult<Meter> {
        Err(GmError::not_implemented("GM-452", "usage metering at the coordinator"))
    }

    pub fn record(&self, _r: &UsageRecord) -> GmResult<()> {
        Err(GmError::not_implemented("GM-452", "usage metering at the coordinator"))
    }
}
