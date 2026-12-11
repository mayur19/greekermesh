//! Seeded snapshot generator. Snapshots are regenerated from (seed, index);
//! only the optimum costs are written to disk.

use crate::io;
use crate::{Profile, SEED};
use gm_common::rng::Rng;
use gm_common::GmResult;
use gm_scheduler::{Node, Snapshot};

pub const TAG: &[u8; 8] = b"GMSCHED1";

pub fn snapshot(seed: u64, i: u64) -> Snapshot {
    let mut r = Rng::new(seed ^ 0x7363_6865_64).fork(i); // "sched"
    let nb = r.range(4, 16) as usize;
    let blocks = (0..nb).map(|_| r.range(200, 1200) as u32).collect();
    let kv_mb = r.range(64, 512) as u32;
    let act_kb = r.range(4, 64) as u32;
    let n = r.range(2, 6) as usize;
    let nodes: Vec<Node> = (0..n)
        .map(|k| Node {
            id: k as u32,
            ram_free_mb: r.range(1_024, 12_288) as u32,
            consent: r.chance(92),
            schedule_open: r.chance(88),
            paused: r.chance(5),
            price: r.range(1, 50) as u32,
            ms_per_block: r.range(20, 400) as f64 / 10.0,
            coord_ms: r.range(10, 800) as f64 / 10.0,
        })
        .collect();
    let mut link_ms = vec![0.0; n * n];
    for a in 0..n {
        for b in a + 1..n {
            let v = r.range(10, 800) as f64 / 10.0;
            link_ms[a * n + b] = v;
            link_ms[b * n + a] = v;
        }
    }
    let max_price = r.range(10, 60) as u32;
    let max_stages = r.range(1, 4) as u32;
    let price_weight = if r.chance(50) { 0.0 } else { r.range(1, 10) as f64 / 100.0 };
    Snapshot { id: i, blocks, kv_mb, act_kb, nodes, link_ms, max_price, max_stages, price_weight }
}

pub fn answers_path(p: &Profile) -> std::path::PathBuf {
    p.dir("scheduler").join("optimum.bin")
}

/// Compute the optimum of every snapshot and write them (f64 LE; NaN means
/// no feasible placement).
pub fn generate(p: &Profile) -> GmResult<()> {
    let opts = io::par_map(p.snapshots, p.threads(), |i| super::reference::optimum(&snapshot(SEED, i)).map(|(c, _)| c).unwrap_or(f64::NAN));
    let body: Vec<u8> = opts.iter().flat_map(|c| c.to_le_bytes()).collect();
    let feasible = opts.iter().filter(|c| !c.is_nan()).count();
    io::write_answers(&answers_path(p), TAG, p.snapshots, SEED, &body)?;
    println!("scheduler: {} snapshots, {} with a feasible placement", p.snapshots, feasible);
    Ok(())
}

pub fn read_answers(p: &Profile) -> GmResult<Vec<f64>> {
    let (n, body) = io::read_answers(&answers_path(p), TAG, SEED)?;
    let v: Vec<f64> = body.chunks_exact(8).map(|c| f64::from_le_bytes(c.try_into().expect("8"))).collect();
    if v.len() as u64 != n || n != p.snapshots {
        return Err(gm_common::GmError::Invalid("scheduler answers do not match the profile; run `gm gen scheduler`".into()));
    }
    Ok(v)
}
