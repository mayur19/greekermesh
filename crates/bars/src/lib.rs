//! The bars: seeded generators, slow reference oracles and pass/total
//! runners for every property GreekerMesh promises.
//!
//! Five bars live here in Rust (scheduler, faults, verification, ledger
//! with its crash points, provider limits). The two engine bars (sharded
//! agreement and kernel correctness) are in C++ under `engine/bars/` and
//! run through the `gm-engine` binary; [`engine`] bridges to it.
//!
//! Each Rust bar has three parts:
//!
//! * `gen`: deterministic inputs from a fixed seed, regenerated on demand
//!   (only reference answers are written to `data/<profile>/<bar>/`)
//! * `reference`: a deliberately simple, slow implementation that defines
//!   the right answer
//! * `run`: drives the product and scores it against the reference
//!
//! Only the `full` profile counts. Anything smaller prints NOT ELIGIBLE.

pub mod engine;
pub mod faults;
pub mod io;
pub mod ledger;
pub mod limits;
pub mod profile;
pub mod result;
pub mod scheduler;
pub mod selftest;
pub mod verification;

pub use profile::Profile;
pub use result::BarResult;

use gm_common::{GmError, GmResult};

/// Shared with the engine bars ("greekerm").
pub const SEED: u64 = 0x6772_6565_6b65_726d;

/// Bar names in the order `gm check all` runs them.
pub const BARS: &[&str] = &["agreement", "scheduler", "faults", "verification", "ledger", "ledger-crash", "limits", "kernels"];

/// What `gm gen <bar>` regenerates. `ledger-crash` reuses the ledger data.
pub fn generate(bar: &str, p: &Profile) -> GmResult<()> {
    match bar {
        "networks" => engine::gen(p, "networks"),
        "agreement" | "kernels" => engine::gen(p, bar),
        "scheduler" => scheduler::gen::generate(p),
        "faults" => faults::gen::generate(p),
        "verification" => verification::gen::generate(p),
        "ledger" | "ledger-crash" => ledger::gen::generate(p),
        "limits" => limits::gen::generate(p),
        _ => Err(GmError::Invalid(format!("unknown bar {bar:?}"))),
    }
}

pub fn check(bar: &str, p: &Profile) -> GmResult<BarResult> {
    match bar {
        "agreement" | "kernels" => engine::check(p, bar),
        "scheduler" => scheduler::run::run(p),
        "faults" => faults::run::run(p),
        "verification" => verification::run::run(p),
        "ledger" => ledger::run::run(p),
        "ledger-crash" => ledger::crash::run(p),
        "limits" => limits::run::run(p),
        _ => Err(GmError::Invalid(format!("unknown bar {bar:?}"))),
    }
}
