//! Sharded execution: sessions, stages, the coordinator, and recovery from
//! worker faults (docs/SPEC.md sections 7, 8 and 12).
//!
//! The coordinator places a request (via the scheduler), starts a session
//! on each stage's worker, streams tokens to the consumer as they are
//! produced, and writes exactly one usage record per request. When a stage
//! fails it either re-places and resumes without repeating or skipping a
//! streamed token, or ends the request with an explicit failure. All of it
//! is pending; these types fix the contract the fault bar checks.

use gm_common::{GmError, GmResult};

#[derive(Debug, Clone, PartialEq)]
pub struct ClusterSpec {
    pub networks_dir: std::path::PathBuf,
    pub net: u8,
    /// Layer boundaries {0, a, ..., n_layers}; one worker per stage.
    pub boundaries: Vec<u32>,
    /// Idle workers that may replace a failed stage.
    pub spare_workers: u32,
    /// Address of the network-fault proxy in front of every worker, if any.
    pub proxy: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaultKind {
    /// The worker process is killed.
    Kill,
    /// The proxy black-holes traffic to the worker for a while.
    Partition,
    /// The proxy delays every frame.
    Slowdown,
    /// The proxy resets the connection.
    Reset,
    /// The proxy forwards a number of bytes, then drops the connection.
    DropAfterBytes,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FaultPlan {
    pub kind: FaultKind,
    pub stage: u32,
    /// The fault fires when this many output tokens have been streamed.
    pub at_token: u32,
    pub duration_ms: u32,
    pub bytes: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FinalStatus {
    Completed,
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsageLine {
    pub request_id: u64,
    pub input_tokens: u32,
    pub output_tokens: u32,
}

/// What the consumer saw, plus what was billed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamOutcome {
    pub status: FinalStatus,
    /// Every token streamed, in order, including any sent before a fault.
    pub tokens: Vec<u32>,
    pub usage: Vec<UsageLine>,
}

pub struct LocalCluster;

impl LocalCluster {
    /// Start one worker process per stage, the spares, and a coordinator,
    /// all on localhost (GM-165).
    pub fn launch(_spec: &ClusterSpec) -> GmResult<LocalCluster> {
        Err(GmError::not_implemented("GM-165", "local cluster launcher (workers plus coordinator)"))
    }

    /// Run one request with a fault injected (GM-353, GM-354).
    pub fn generate_with_fault(&mut self, _request_id: u64, _input: &[u32], _max_new: u32, _fault: &FaultPlan) -> GmResult<StreamOutcome> {
        Err(GmError::not_implemented("GM-353", "retry on a new placement before the first token"))
    }

    pub fn shutdown(self) -> GmResult<()> {
        Ok(())
    }
}

/// The coordinator service (GM-154).
pub struct Coordinator;

impl Coordinator {
    pub fn open(_data: &std::path::Path) -> GmResult<Coordinator> {
        Err(GmError::not_implemented("GM-154", "pipeline coordinator"))
    }
}
