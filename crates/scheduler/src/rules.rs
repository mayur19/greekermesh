//! Placement rules (GM-301, done).
//!
//! A snapshot is one scheduling decision: a network cut into blocks of
//! layers, the candidate nodes as the registry sees them right now, the
//! link latencies between them, and the consumer's limits.
//!
//! * A node is **eligible** only if its owner consented, its schedule
//!   window is open, it is not paused, and its unit price is within the
//!   consumer's maximum.
//! * A **stage** runs a contiguous range of blocks on one node. Its memory
//!   need is the sum of its blocks plus one KV-cache reserve, and must fit
//!   the node's free memory.
//! * A **placement** covers every block exactly once, in order, with
//!   distinct nodes and at most `max_stages` stages.
//! * Its **objective** (lower is better) is per-token latency plus a price
//!   term: coordinator to first node, compute on every stage, every hop
//!   (link latency plus activation transfer), last node back to the
//!   coordinator, plus `price_weight` times the total unit price.

#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub id: u32,
    pub ram_free_mb: u32,
    pub consent: bool,
    pub schedule_open: bool,
    pub paused: bool,
    /// Micro-credits per block per token.
    pub price: u32,
    /// Measured compute time per block per token, milliseconds.
    pub ms_per_block: f64,
    /// Round trip to the coordinator, milliseconds.
    pub coord_ms: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Snapshot {
    pub id: u64,
    /// Memory each block of layers needs, MB.
    pub blocks: Vec<u32>,
    pub kv_mb: u32,
    /// Activation size handed between stages per token, KB.
    pub act_kb: u32,
    pub nodes: Vec<Node>,
    /// Symmetric link latency matrix, row-major, nodes x nodes, ms.
    pub link_ms: Vec<f64>,
    pub max_price: u32,
    pub max_stages: u32,
    pub price_weight: f64,
}

/// Milliseconds per KB of activation on a hop.
pub const MS_PER_KB: f64 = 0.01;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stage {
    pub node: usize,
    pub start: u32,
    pub end: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placement {
    pub stages: Vec<Stage>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Violation {
    Empty,
    TooManyStages,
    UnknownNode(usize),
    NodeReused(usize),
    NotEligible(usize),
    Gap { expected: u32, found: u32 },
    EmptyStage(usize),
    Incomplete,
    OutOfMemory(usize),
}

impl Snapshot {
    pub fn link(&self, a: usize, b: usize) -> f64 {
        self.link_ms[a * self.nodes.len() + b]
    }

    pub fn eligible(&self, n: usize) -> bool {
        let node = &self.nodes[n];
        node.consent && node.schedule_open && !node.paused && node.price <= self.max_price
    }

    pub fn range_mb(&self, start: u32, end: u32) -> u64 {
        self.blocks[start as usize..end as usize].iter().map(|b| *b as u64).sum::<u64>() + self.kv_mb as u64
    }

    pub fn fits(&self, n: usize, start: u32, end: u32) -> bool {
        self.range_mb(start, end) <= self.nodes[n].ram_free_mb as u64
    }

    /// Cost of running blocks [start, end) on node `n`, excluding hops.
    pub fn stage_cost(&self, n: usize, start: u32, end: u32) -> f64 {
        let len = (end - start) as f64;
        let node = &self.nodes[n];
        node.ms_per_block * len + self.price_weight * node.price as f64 * len
    }

    pub fn hop_cost(&self, a: usize, b: usize) -> f64 {
        self.link(a, b) + self.act_kb as f64 * MS_PER_KB
    }
}

/// The objective, computed in the same order as the reference so equal
/// placements give bit-equal values.
pub fn objective(s: &Snapshot, p: &Placement) -> f64 {
    let first = p.stages[0];
    let mut cost = s.nodes[first.node].coord_ms + s.stage_cost(first.node, first.start, first.end);
    for w in p.stages.windows(2) {
        cost += s.hop_cost(w[0].node, w[1].node) + s.stage_cost(w[1].node, w[1].start, w[1].end);
    }
    cost + s.nodes[p.stages[p.stages.len() - 1].node].coord_ms
}

/// Check every rule. Returns the objective when the placement is feasible.
pub fn check(s: &Snapshot, p: &Placement) -> Result<f64, Violation> {
    if p.stages.is_empty() {
        return Err(Violation::Empty);
    }
    if p.stages.len() > s.max_stages as usize {
        return Err(Violation::TooManyStages);
    }
    let mut used = vec![false; s.nodes.len()];
    let mut next = 0u32;
    for (i, st) in p.stages.iter().enumerate() {
        if st.node >= s.nodes.len() {
            return Err(Violation::UnknownNode(st.node));
        }
        if used[st.node] {
            return Err(Violation::NodeReused(st.node));
        }
        used[st.node] = true;
        if !s.eligible(st.node) {
            return Err(Violation::NotEligible(st.node));
        }
        if st.start != next {
            return Err(Violation::Gap { expected: next, found: st.start });
        }
        if st.end <= st.start || st.end as usize > s.blocks.len() {
            return Err(Violation::EmptyStage(i));
        }
        if !s.fits(st.node, st.start, st.end) {
            return Err(Violation::OutOfMemory(st.node));
        }
        next = st.end;
    }
    if next as usize != s.blocks.len() {
        return Err(Violation::Incomplete);
    }
    Ok(objective(s, p))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snap() -> Snapshot {
        let node = |id, ram| Node { id, ram_free_mb: ram, consent: true, schedule_open: true, paused: false, price: 10, ms_per_block: 2.0, coord_ms: 5.0 };
        Snapshot {
            id: 0,
            blocks: vec![100, 100, 100],
            kv_mb: 50,
            act_kb: 10,
            nodes: vec![node(0, 400), node(1, 260)],
            link_ms: vec![0.0, 3.0, 3.0, 0.0],
            max_price: 20,
            max_stages: 2,
            price_weight: 0.0,
        }
    }

    #[test]
    fn feasibility_rules() {
        let s = snap();
        let one = Placement { stages: vec![Stage { node: 0, start: 0, end: 3 }] };
        assert_eq!(check(&s, &one), Ok(5.0 + 6.0 + 5.0));
        let two = Placement { stages: vec![Stage { node: 0, start: 0, end: 1 }, Stage { node: 1, start: 1, end: 3 }] };
        assert_eq!(check(&s, &two), Ok(5.0 + 2.0 + 3.0 + 0.1 + 4.0 + 5.0));
        let too_big = Placement { stages: vec![Stage { node: 1, start: 0, end: 3 }] };
        assert_eq!(check(&s, &too_big), Err(Violation::OutOfMemory(1)));
        let gap = Placement { stages: vec![Stage { node: 0, start: 0, end: 1 }, Stage { node: 1, start: 2, end: 3 }] };
        assert_eq!(check(&s, &gap), Err(Violation::Gap { expected: 1, found: 2 }));
        let reuse = Placement { stages: vec![Stage { node: 0, start: 0, end: 1 }, Stage { node: 0, start: 1, end: 3 }] };
        assert_eq!(check(&s, &reuse), Err(Violation::NodeReused(0)));
        let mut s2 = s.clone();
        s2.nodes[0].consent = false;
        assert_eq!(check(&s2, &one), Err(Violation::NotEligible(0)));
    }
}
