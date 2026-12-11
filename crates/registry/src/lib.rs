//! Node registry and identity (docs/SPEC.md section 10).
//!
//! Each provider device gets a persistent key pair; the node ID is the
//! SHA-256 of its public key. Registration is a challenge-response so a
//! node proves it holds the key. Capabilities come from measured
//! benchmarks, never from what a node says about itself.
//!
//! Everything here is pending; the types fix the shape other crates use.

use gm_common::{GmError, GmResult};
use gm_probe::DeviceInfo;

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(pub String);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeStatus {
    Registered,
    Qualified,
    Active,
    Paused,
    Suspended,
    Banned,
}

#[derive(Debug, Clone)]
pub struct NodeRecord {
    pub id: NodeId,
    pub public_key: Vec<u8>,
    pub device: DeviceInfo,
    pub status: NodeStatus,
    pub registered_at: u64,
    pub last_heartbeat: u64,
    /// Measured decode speed per layer for each network, tokens/s (GM-255).
    pub measured: Vec<(String, f64)>,
    pub reputation: f64,
}

pub struct Registry;

impl Registry {
    pub fn open(_dir: &std::path::Path) -> GmResult<Registry> {
        Err(GmError::not_implemented("GM-261", "registry persistence"))
    }

    pub fn register(&self, _public_key: &[u8], _device: DeviceInfo, _challenge_signature: &[u8]) -> GmResult<NodeId> {
        Err(GmError::not_implemented("GM-252", "node registration handshake"))
    }

    pub fn heartbeat(&self, _id: &NodeId, _now: u64) -> GmResult<()> {
        Err(GmError::not_implemented("GM-254", "heartbeats and liveness leases"))
    }

    pub fn qualify(&self, _id: &NodeId) -> GmResult<()> {
        Err(GmError::not_implemented("GM-256", "provider qualification rules"))
    }

    pub fn suspend(&self, _id: &NodeId, _reason: &str) -> GmResult<()> {
        Err(GmError::not_implemented("GM-262", "suspend and ban with recorded reasons"))
    }
}

/// A persistent node key pair (GM-251).
pub fn generate_identity(_dir: &std::path::Path) -> GmResult<(NodeId, Vec<u8>)> {
    Err(GmError::not_implemented("GM-251", "persistent node identity key pair"))
}
