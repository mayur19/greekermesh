//! Scale profiles. `full` is the only eligible one.

use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct Profile {
    pub name: &'static str,
    pub eligible: bool,
    pub snapshots: u64,
    pub faults: u64,
    pub verify_jobs: u64,
    pub verify_workers: u32,
    pub ledger_events: u64,
    pub ledger_windows: u64,
    pub consumers: u32,
    pub providers: u32,
    pub crash_points: u64,
    pub crash_events: u64,
    pub limit_providers: u32,
    pub scenarios_per_provider: u32,
    pub events_per_scenario: u32,
    /// data/<profile>
    pub root: PathBuf,
    /// Repository root.
    pub repo: PathBuf,
}

impl Profile {
    pub fn full(repo: PathBuf) -> Profile {
        Profile {
            name: "full",
            eligible: true,
            snapshots: 1_000_000,
            faults: 2_000,
            verify_jobs: 100_000,
            verify_workers: 400,
            ledger_events: 10_000_000,
            ledger_windows: 500,
            consumers: 2_000,
            providers: 1_000,
            crash_points: 2_000,
            crash_events: 200_000,
            limit_providers: 256,
            scenarios_per_provider: 12,
            events_per_scenario: 60,
            root: repo.join("data").join("full"),
            repo,
        }
    }

    pub fn small(repo: PathBuf) -> Profile {
        Profile {
            name: "small",
            eligible: false,
            snapshots: 20_000,
            faults: 200,
            verify_jobs: 5_000,
            verify_workers: 100,
            ledger_events: 200_000,
            ledger_windows: 100,
            consumers: 200,
            providers: 100,
            crash_points: 100,
            crash_events: 20_000,
            limit_providers: 32,
            scenarios_per_provider: 4,
            events_per_scenario: 60,
            root: repo.join("data").join("small"),
            repo,
        }
    }

    pub fn by_name(name: &str, repo: PathBuf) -> Option<Profile> {
        match name {
            "full" => Some(Profile::full(repo)),
            "small" => Some(Profile::small(repo)),
            _ => None,
        }
    }

    pub fn dir(&self, bar: &str) -> PathBuf {
        self.root.join(bar)
    }

    pub fn networks_dir(&self) -> PathBuf {
        self.repo.join("data").join("networks")
    }

    /// Worker threads for generators and references.
    pub fn threads(&self) -> usize {
        std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1)
    }
}
