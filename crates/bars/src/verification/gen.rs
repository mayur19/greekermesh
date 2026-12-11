//! Workers, jobs and claims, regenerated from the seed.

use crate::{Profile, SEED};
use gm_common::rng::Rng;
use gm_common::{sha256, GmResult};
use gm_verify::{Claim, Digest, Job};

pub const DIM: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cheat {
    Honest,
    RandomOutput,
    SkipLayer,
    Replay,
    Untouched,
}

impl Cheat {
    /// Percent of its jobs a cheater of this kind cheats on.
    pub fn rate(self) -> u32 {
        match self {
            Cheat::Honest => 0,
            Cheat::RandomOutput => 30,
            Cheat::SkipLayer => 50,
            Cheat::Replay => 25,
            Cheat::Untouched => 20,
        }
    }
}

pub fn worker_kind(seed: u64, w: u32) -> Cheat {
    let mut r = Rng::new(seed ^ 0x776f_726b).fork(w as u64); // "work"
    if !r.chance(8) {
        return Cheat::Honest;
    }
    [Cheat::RandomOutput, Cheat::SkipLayer, Cheat::Replay, Cheat::Untouched][r.below(4) as usize]
}

pub fn job(seed: u64, i: u64, workers: u32) -> Job {
    let mut r = Rng::new(seed ^ 0x6a6f_62).fork(i); // "job"
    Job { id: i, worker: r.below(workers as u64) as u32, input_seed: r.next_u64(), layers: r.range(1, 6) as u8, nonce: r.next_u64() }
}

fn layer_matrix(l: u8) -> [[u32; DIM]; DIM] {
    let mut r = Rng::new(0x6c61_7965_72 + l as u64); // "layer"
    let mut m = [[0u32; DIM]; DIM];
    for row in m.iter_mut() {
        for v in row.iter_mut() {
            *v = r.next_u64() as u32;
        }
    }
    m
}

/// The honest computation with `layers` layers (wrapping integer maths).
pub fn compute(j: &Job, layers: u8) -> Digest {
    let mut r = Rng::new(j.input_seed);
    let mut x: [u32; DIM] = std::array::from_fn(|_| r.next_u64() as u32);
    for l in 0..layers {
        let m = layer_matrix(l);
        let mut y = [0u32; DIM];
        for (row, out) in m.iter().zip(y.iter_mut()) {
            *out = row.iter().zip(&x).fold(0u32, |a, (w, v)| a.wrapping_add(w.wrapping_mul(*v)));
        }
        x = y;
    }
    let mut h = sha256::Sha256::new();
    for v in x {
        h.update(&v.to_le_bytes());
    }
    h.update(&j.nonce.to_le_bytes());
    let d = h.finish();
    d[..16].try_into().expect("16 bytes")
}

pub fn honest(j: &Job) -> Digest {
    compute(j, j.layers)
}

/// Every job and the claim its worker returned.
pub fn claims(seed: u64, jobs: u64, workers: u32) -> (Vec<Job>, Vec<Claim>) {
    let js: Vec<Job> = (0..jobs).map(|i| job(seed, i, workers)).collect();
    let kinds: Vec<Cheat> = (0..workers).map(|w| worker_kind(seed, w)).collect();
    let mut last_digest: Vec<Option<Digest>> = vec![None; workers as usize];
    let mut cs = Vec::with_capacity(js.len());
    for j in &js {
        let kind = kinds[j.worker as usize];
        let mut r = Rng::new(seed ^ 0x6368_6561_74).fork(j.id); // "cheat"
        let right = honest(j);
        let digest = if kind != Cheat::Honest && r.chance(kind.rate()) {
            let random: Digest = r.bytes(16).try_into().expect("16");
            match kind {
                Cheat::RandomOutput | Cheat::Honest => random,
                Cheat::SkipLayer if j.layers > 1 => compute(j, j.layers - 1),
                Cheat::SkipLayer => random,
                Cheat::Replay => last_digest[j.worker as usize].unwrap_or(random),
                Cheat::Untouched => compute(j, 0),
            }
        } else {
            right
        };
        last_digest[j.worker as usize] = Some(digest);
        cs.push(Claim { job: j.id, worker: j.worker, digest });
    }
    (js, cs)
}

pub fn generate(p: &Profile) -> GmResult<()> {
    let (jobs, claims) = claims(SEED, p.verify_jobs, p.verify_workers);
    let wrong = jobs.iter().zip(&claims).filter(|(j, c)| honest(j) != c.digest).count();
    let cheaters = (0..p.verify_workers).filter(|&w| worker_kind(SEED, w) != Cheat::Honest).count();
    println!("verification: {} jobs, {} workers ({} cheaters), {} wrong results", jobs.len(), p.verify_workers, cheaters, wrong);
    Ok(())
}
