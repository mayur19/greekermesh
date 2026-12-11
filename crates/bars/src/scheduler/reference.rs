//! The answer key: an exact dynamic program, plus a brute-force enumerator
//! used only by a self-test to cross-check it on small snapshots.

use gm_scheduler::{Placement, Snapshot, Stage};

/// The optimal placement and its objective, or None when nothing fits.
///
/// State: (set of nodes used, last node, blocks covered so far). Masks are
/// visited in increasing order, so every state is final before it is
/// extended. Costs are added in the same order as `rules::objective`, so
/// the optimum's objective is bit-identical to what the checker computes.
pub fn optimum(s: &Snapshot) -> Option<(f64, Placement)> {
    let n = s.nodes.len();
    let l = s.blocks.len();
    let states = (1usize << n) * n * (l + 1);
    let idx = |mask: usize, last: usize, pos: usize| (mask * n + last) * (l + 1) + pos;
    let mut cost = vec![f64::INFINITY; states];
    // (previous mask, previous last, previous pos) for reconstruction.
    let mut from = vec![usize::MAX; states];
    for j in (0..n).filter(|&j| s.eligible(j)) {
        for e in 1..=l {
            if s.fits(j, 0, e as u32) {
                cost[idx(1 << j, j, e)] = s.nodes[j].coord_ms + s.stage_cost(j, 0, e as u32);
            }
        }
    }
    for mask in 1..(1usize << n) {
        if mask.count_ones() >= s.max_stages {
            continue;
        }
        for last in (0..n).filter(|&b| mask & (1 << b) != 0) {
            for pos in 1..l {
                let c = cost[idx(mask, last, pos)];
                if !c.is_finite() {
                    continue;
                }
                for k in (0..n).filter(|&k| mask & (1 << k) == 0 && s.eligible(k)) {
                    for e in pos + 1..=l {
                        if !s.fits(k, pos as u32, e as u32) {
                            break; // longer ranges only need more memory
                        }
                        let cand = c + (s.hop_cost(last, k) + s.stage_cost(k, pos as u32, e as u32));
                        let t = idx(mask | (1 << k), k, e);
                        if cand < cost[t] {
                            cost[t] = cand;
                            from[t] = idx(mask, last, pos);
                        }
                    }
                }
            }
        }
    }
    let mut best: Option<(f64, usize)> = None;
    for mask in 1..(1usize << n) {
        if mask.count_ones() > s.max_stages {
            continue;
        }
        for last in (0..n).filter(|&b| mask & (1 << b) != 0) {
            let c = cost[idx(mask, last, l)];
            if c.is_finite() {
                let total = c + s.nodes[last].coord_ms;
                if best.is_none_or(|(b, _)| total < b) {
                    best = Some((total, idx(mask, last, l)));
                }
            }
        }
    }
    let (total, mut at) = best?;
    let mut stages = Vec::new();
    loop {
        let pos = at % (l + 1);
        let last = (at / (l + 1)) % n;
        let prev = from[at];
        let start = if prev == usize::MAX { 0 } else { prev % (l + 1) };
        stages.push(Stage { node: last, start: start as u32, end: pos as u32 });
        if prev == usize::MAX {
            break;
        }
        at = prev;
    }
    stages.reverse();
    Some((total, Placement { stages }))
}

/// Every feasible placement, by recursion. Exponential; small inputs only.
pub fn brute_force(s: &Snapshot) -> Option<f64> {
    fn go(s: &Snapshot, used: &mut Vec<bool>, stages: &mut Vec<Stage>, pos: u32, best: &mut Option<f64>) {
        if pos as usize == s.blocks.len() {
            if let Ok(c) = gm_scheduler::check(s, &Placement { stages: stages.clone() }) {
                if best.is_none_or(|b| c < b) {
                    *best = Some(c);
                }
            }
            return;
        }
        if stages.len() as u32 >= s.max_stages {
            return;
        }
        for k in 0..s.nodes.len() {
            if used[k] {
                continue;
            }
            for e in pos + 1..=s.blocks.len() as u32 {
                used[k] = true;
                stages.push(Stage { node: k, start: pos, end: e });
                go(s, used, stages, e, best);
                stages.pop();
                used[k] = false;
            }
        }
    }
    let mut best = None;
    go(s, &mut vec![false; s.nodes.len()], &mut Vec::new(), 0, &mut best);
    best
}
