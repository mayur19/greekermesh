//! Self-tests. They are not bars: they show that each answer key and
//! checker accepts a correct implementation and catches planted bugs, so a
//! score of 0 means "not built yet" and not "the checker is broken".

use crate::engine::{self, agreement};
use crate::faults::{gen as fgen, reference as fref};
use crate::ledger::gen::Shape;
use crate::ledger::reference::{replay_with, Planted};
use crate::limits::{gen as lgen, reference as lref, run as lrun};
use crate::scheduler::{gen as sgen, reference as sref, run as srun};
use crate::verification::{gen as vgen, reference as vref};
use crate::{BarResult, Profile, SEED};
use gm_common::rng::Rng;
use gm_pipeline::{FinalStatus, StreamOutcome, UsageLine};
use gm_provider::{Action, Event, Reason};
use gm_scheduler::{Placement, Snapshot, Stage};
use gm_verify::{Claim, Job, Reexecute, Verdicts};

fn st(name: &str, pass: u64, total: u64, ok: bool) -> BarResult {
    BarResult::self_test(name, pass, total, ok)
}

pub fn run_all(p: &Profile) -> Vec<BarResult> {
    let mut out = Vec::new();
    let (a, b) = gm_common::sha256::self_test();
    out.push(st("sha256-vectors", a as u64, b as u64, a == b));
    out.push(frame_corruption());
    out.push(scheduler_brute_force());
    out.push(scheduler_self_consistent());
    out.push(scheduler_memory_blind());
    out.push(scheduler_fakes());
    out.push(fault_judge(p));
    out.extend(verification(p));
    out.push(ledger_planted());
    out.push(ledger_journal_cuts(p));
    out.push(ledger_double_payout());
    out.extend(limits());
    out.push(netproxy(p));
    match engine::selftests(p) {
        Ok(v) => out.extend(v),
        Err(e) => {
            let mut r = st("engine-self-tests", 0, 1, false);
            r.notes.push(e.to_string());
            out.push(r);
        }
    }
    out
}

fn frame_corruption() -> BarResult {
    use gm_frame::{decode_one, Frame, Kind};
    let mut r = Rng::new(SEED ^ 0xf4a3);
    let (mut rejected, total) = (0u64, 10_000u64);
    for i in 0..total {
        let len = r.below(300) as usize;
        let payload = r.bytes(len);
        let mut wire = Frame::new(Kind::Activation, i as u32, i as u32, payload).encode();
        let at = r.below(wire.len() as u64) as usize;
        wire[at] ^= 1 << r.below(8);
        if decode_one(&wire).is_err() {
            rejected += 1;
        }
    }
    st("frame-codec-rejects-corruption", rejected, total, rejected == total)
}

/// A small snapshot: at most 4 nodes and 8 blocks, so brute force is cheap.
fn small_snapshot(i: u64) -> Snapshot {
    let mut s = sgen::snapshot(SEED ^ 0xb7, i);
    let n = s.nodes.len().min(4);
    let link: Vec<f64> = (0..n * n).map(|k| s.link_ms[(k / n) * s.nodes.len() + k % n]).collect();
    s.nodes.truncate(n);
    s.link_ms = link;
    s.blocks.truncate(8);
    s
}

fn scheduler_brute_force() -> BarResult {
    let total = 2_000u64;
    let ok = (0..total)
        .filter(|&i| {
            let s = small_snapshot(i);
            let dp = sref::optimum(&s).map(|(c, _)| c);
            match (dp, sref::brute_force(&s)) {
                (None, None) => true,
                (Some(a), Some(b)) => (a - b).abs() <= 1e-9 * b.abs().max(1.0),
                _ => false,
            }
        })
        .count() as u64;
    st("scheduler-optimum-matches-brute-force", ok, total, ok == total)
}

fn scheduler_self_consistent() -> BarResult {
    let total = 5_000u64;
    let ok = (0..total)
        .filter(|&i| {
            let s = sgen::snapshot(SEED, i);
            match sref::optimum(&s) {
                None => true,
                Some((c, p)) => gm_scheduler::check(&s, &p) == Ok(c),
            }
        })
        .count() as u64;
    st("scheduler-optimum-passes-checker", ok, total, ok == total)
}

fn optima(n: u64) -> Vec<f64> {
    (0..n).map(|i| sref::optimum(&sgen::snapshot(SEED, i)).map(|(c, _)| c).unwrap_or(f64::NAN)).collect()
}

/// Everything on the fastest eligible node, ignoring memory.
fn memory_blind(s: &Snapshot) -> Option<Placement> {
    let best = (0..s.nodes.len()).filter(|&k| s.eligible(k)).min_by(|&a, &b| s.nodes[a].ms_per_block.total_cmp(&s.nodes[b].ms_per_block))?;
    Some(Placement { stages: vec![Stage { node: best, start: 0, end: s.blocks.len() as u32 }] })
}

fn scheduler_memory_blind() -> BarResult {
    let n = 5_000u64;
    let opts = optima(n);
    let (mut overruns, mut caught) = (0u64, 0u64);
    for i in 0..n {
        let s = sgen::snapshot(SEED, i);
        if let Some(p) = memory_blind(&s) {
            let st0 = p.stages[0];
            if !s.fits(st0.node, st0.start, st0.end) {
                overruns += 1;
                if !srun::judge(&s, opts[i as usize], Some(&p)) {
                    caught += 1;
                }
            }
        }
    }
    st("scheduler-catches-memory-blind-placer", caught, overruns, caught == overruns && overruns > 0)
}

fn scheduler_fakes() -> BarResult {
    let n = 5_000u64;
    let opts = optima(n);
    let all_on_first = srun::score(n, &opts, |s| Some(Placement { stages: vec![Stage { node: 0, start: 0, end: s.blocks.len() as u32 }] }));
    let refuse = srun::score(n, &opts, |_| None);
    let mut r = st("scheduler-fakes-score-low", all_on_first.max(refuse), n, all_on_first * 2 < n && refuse * 2 < n);
    r.notes.push(format!("everything-on-node-0 scores {all_on_first}, always-refuse scores {refuse}"));
    r
}

fn fault_judge(p: &Profile) -> BarResult {
    let records = match agreement::read(p) {
        Ok(r) => r,
        Err(e) => {
            let mut r = st("fault-judge-catches-planted-outcomes", 0, 1, false);
            r.notes.push(e.to_string());
            return r;
        }
    };
    let (mut ok, mut total) = (0u64, 0u64);
    for i in 0..1_000u64 {
        let s = fgen::scenario(SEED, i, &records);
        let rec = &records[s.request];
        let usage = |n: usize| vec![UsageLine { request_id: i, input_tokens: rec.input.len() as u32, output_tokens: n as u32 }];
        let good = StreamOutcome { status: FinalStatus::Completed, tokens: rec.expected.clone(), usage: usage(rec.expected.len()) };
        let mut dup = rec.expected.clone();
        dup.insert(s.plan.at_token as usize, rec.expected[s.plan.at_token as usize]);
        let planted = [
            StreamOutcome { status: FinalStatus::Completed, tokens: dup.clone(), usage: usage(dup.len()) },
            StreamOutcome { usage: [usage(rec.expected.len()), usage(rec.expected.len())].concat(), ..good.clone() },
            StreamOutcome { status: FinalStatus::Completed, tokens: rec.expected[..rec.expected.len() - 1].to_vec(), usage: usage(rec.expected.len() - 1) },
            StreamOutcome { usage: usage(rec.expected.len() + 1), ..good.clone() },
        ];
        total += 1 + planted.len() as u64;
        if fref::judge(&s, rec, i, &good) == fref::Verdict::Ok {
            ok += 1;
        }
        ok += planted.iter().filter(|o| fref::judge(&s, rec, i, o) != fref::Verdict::Ok).count() as u64;
        if fref::must_complete(&s) {
            total += 1;
            let failed = StreamOutcome { status: FinalStatus::Failed("gave up".into()), tokens: vec![], usage: usage(0) };
            if fref::judge(&s, rec, i, &failed) != fref::Verdict::Ok {
                ok += 1;
            }
        }
    }
    st("fault-judge-catches-planted-outcomes", ok, total, ok == total)
}

/// A simple honest strategy: re-execute a random 11% sample (just under the
/// 12% budget), slash any worker caught, reject all of a slashed worker's
/// jobs.
fn sampling_verifier(jobs: &[Job], claims: &[Claim], rx: &mut dyn Reexecute) -> Verdicts {
    let mut r = Rng::new(SEED ^ 0x5a);
    let mut slashed = std::collections::BTreeSet::new();
    for (j, c) in jobs.iter().zip(claims) {
        if r.below(1_000) < 110 && rx.reexecute(j) != c.digest {
            slashed.insert(c.worker);
        }
    }
    Verdicts { accepted: claims.iter().map(|c| !slashed.contains(&c.worker)).collect(), slashed: slashed.into_iter().collect() }
}

fn verification(p: &Profile) -> Vec<BarResult> {
    // Same population size as the full bar, on a different seed.
    let full = Profile::full(p.repo.clone());
    let (jobs, claims) = vgen::claims(SEED ^ 0x77, full.verify_jobs, full.verify_workers);
    let mut rx = vref::CountingReexec::default();
    let v = sampling_verifier(&jobs, &claims, &mut rx);
    let s = vref::score(&jobs, &claims, &v, &rx.log);
    let mut achievable = st("verification-simple-sampler-passes", s.pass(), s.total, s.gate_failures.is_empty() && s.pass() * 100 >= s.total * 90);
    achievable.notes.extend(s.gate_failures.clone());
    achievable.notes.push("passes every gate; it loses points by rejecting the honest results of slashed workers".into());

    let truth: Vec<bool> = jobs.iter().zip(&claims).map(|(j, c)| vgen::honest(j) == c.digest).collect();
    let cheaters: Vec<u32> = {
        let mut w: Vec<u32> = claims.iter().zip(&truth).filter(|(_, t)| !**t).map(|(c, _)| c.worker).collect();
        w.sort_unstable();
        w.dedup();
        w
    };
    let fakes: Vec<(&str, Verdicts, Vec<u64>)> = vec![
        ("accept-all", Verdicts { accepted: vec![true; jobs.len()], slashed: vec![] }, vec![]),
        ("re-execute-everything", Verdicts { accepted: truth.clone(), slashed: cheaters.clone() }, jobs.iter().map(|j| j.id).collect()),
        ("omniscient-without-proof", Verdicts { accepted: truth.clone(), slashed: cheaters.clone() }, vec![]),
        ("slash-everyone", Verdicts { accepted: vec![false; jobs.len()], slashed: (0..full.verify_workers).collect() }, jobs.iter().take(5_000).map(|j| j.id).collect()),
    ];
    let caught = fakes.iter().filter(|(_, v, log)| vref::score(&jobs, &claims, v, log).pass() == 0).count() as u64;
    let mut gates = st("verification-gates-catch-fakes", caught, fakes.len() as u64, caught == fakes.len() as u64);
    gates.notes.push(fakes.iter().map(|f| f.0).collect::<Vec<_>>().join(", "));
    vec![achievable, gates]
}

fn ledger_planted() -> BarResult {
    let sh = Shape { events: 100_000, windows: 5, consumers: 200, providers: 100 };
    let good = replay_with(SEED, &sh, sh.events, Planted::None);
    let bugs = [Planted::AcceptDuplicates, Planted::FeeRoundsUp, Planted::FloorOnlySplit];
    let caught = bugs.iter().filter(|b| replay_with(SEED, &sh, sh.events, **b).windows != good.windows).count() as u64;
    st("ledger-digests-catch-planted-bugs", caught, bugs.len() as u64, caught == bugs.len() as u64)
}

/// Cut a journal of ledger postings at every byte offset of a sample and
/// check recovery yields an exact prefix of whole records.
fn ledger_journal_cuts(p: &Profile) -> BarResult {
    use gm_storage::journal::{frame, parse_frames};
    let records: Vec<Vec<u8>> = (0..300u64).map(|i| format!("posting {i} {}", i * 7919 % 1000).into_bytes()).collect();
    let mut bytes = Vec::new();
    let mut ends = Vec::new();
    for r in &records {
        bytes.extend_from_slice(&frame(r));
        ends.push(bytes.len());
    }
    let mut ok = 0u64;
    for cut in 0..=bytes.len() {
        let (got, valid) = parse_frames(&bytes[..cut]);
        let whole = ends.iter().filter(|e| **e <= cut).count();
        if got.len() == whole && got[..] == records[..whole] && valid == if whole == 0 { 0 } else { ends[whole - 1] } {
            ok += 1;
        }
    }
    let _ = p;
    let total = bytes.len() as u64 + 1;
    st("ledger-journal-recovers-at-every-cut", ok, total, ok == total)
}

/// Simulate two settlement designs against a payout receiver, crashing
/// after every possible step and recovering:
///
/// * send-then-journal: send payout k, then journal it. Recovery re-sends
///   whatever is not journaled. Has no idempotency key.
/// * journal-then-send: journal intent k, then send with key k. Recovery
///   re-sends every journaled intent; the receiver drops keys it has seen.
///
/// The simulation must find double payouts in the first design and none in the
/// second; the ledger-crash bar applies the same test to the product.
fn ledger_double_payout() -> BarResult {
    #[derive(Default)]
    struct Receiver {
        paid: Vec<u32>,
        keys: std::collections::BTreeSet<u32>,
    }
    impl Receiver {
        fn send(&mut self, k: u32, key: Option<u32>) {
            if let Some(key) = key {
                if !self.keys.insert(key) {
                    return;
                }
            }
            self.paid.push(k);
        }
        fn doubles(&self) -> usize {
            let mut v = self.paid.clone();
            v.sort_unstable();
            let n = v.len();
            v.dedup();
            n - v.len()
        }
    }
    let payouts = 50u32;
    let (mut naive_doubles, mut safe_doubles, mut runs) = (0usize, 0usize, 0u64);
    for crash_after in 0..=payouts * 2 {
        runs += 1;
        // send-then-journal
        let (mut rx, mut journal) = (Receiver::default(), Vec::new());
        for step in 0..crash_after {
            let k = step / 2;
            if step % 2 == 0 { rx.send(k, None) } else { journal.push(k) }
        }
        for k in 0..payouts {
            if !journal.contains(&k) {
                rx.send(k, None);
            }
        }
        naive_doubles += rx.doubles();
        // journal-then-send
        let (mut rx, mut intents) = (Receiver::default(), Vec::new());
        for step in 0..crash_after {
            let k = step / 2;
            if step % 2 == 0 { intents.push(k) } else { rx.send(k, Some(k)) }
        }
        for k in 0..payouts {
            if !intents.contains(&k) {
                intents.push(k);
            }
        }
        for &k in &intents {
            rx.send(k, Some(k));
        }
        safe_doubles += rx.doubles();
        if rx.paid.len() != payouts as usize {
            safe_doubles += 1;
        }
    }
    let mut r = st("ledger-crash-sim-catches-double-payout", runs, runs, naive_doubles > 0 && safe_doubles == 0);
    r.notes.push(format!("send-then-journal paid twice {naive_doubles} times; journal-then-send {safe_doubles}"));
    r
}

fn limits() -> Vec<BarResult> {
    let (providers, scen) = (64u32, 8u32);
    let (mut ref_ok, mut allow_caught, mut refuse_caught, mut total) = (0u64, 0u64, 0u64, 0u64);
    for pv in 0..providers {
        for s in 0..scen {
            let sc = lgen::scenario(SEED ^ 0x11, pv, s, 60);
            total += 1;
            let mut r = lref::Reference::new(&sc.envelope, sc.start_minute);
            let as_product = lrun::drive(&sc, |e| Ok(r.on_event(e))).expect("reference never fails");
            if lrun::judge(&sc, &as_product) {
                ref_ok += 1;
            }
            let allow = lrun::drive(&sc, |e| Ok(match e {
                Event::Offer { job, .. } => vec![Action::Accept(*job)],
                _ => vec![],
            }))
            .expect("fake");
            if lref::invariants(&sc.envelope, sc.start_minute, &sc.events, &allow).is_some() {
                allow_caught += 1;
            }
            let refuse = lrun::drive(&sc, |e| Ok(match e {
                Event::Offer { job, .. } => vec![Action::Reject(*job, Reason::Concurrency)],
                _ => vec![],
            }))
            .expect("fake");
            if !lrun::judge(&sc, &refuse) {
                refuse_caught += 1;
            }
        }
    }
    vec![
        st("limits-reference-passes-its-own-checks", ref_ok, total, ref_ok == total),
        st("limits-invariants-catch-accept-everything", allow_caught, total, allow_caught * 100 >= total * 95),
        st("limits-oracle-catches-refuse-everything", refuse_caught, total, refuse_caught * 100 >= total * 95),
    ]
}

fn netproxy(p: &Profile) -> BarResult {
    let script = p.repo.join("mock-services").join("test_services.py");
    let out = std::process::Command::new("python3").arg("-I").arg(&script).output();
    match out {
        Ok(o) => {
            let text = String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr);
            let ran = text.lines().find_map(|l| l.strip_prefix("Ran ").and_then(|r| r.split_whitespace().next()).and_then(|n| n.parse::<u64>().ok())).unwrap_or(0);
            let failed = !o.status.success();
            let mut r = st("mock-services-behave-as-documented", if failed { 0 } else { ran }, ran.max(1), !failed && ran > 0);
            if failed {
                r.notes.push(text.lines().rev().take(3).collect::<Vec<_>>().join(" | "));
            }
            r
        }
        Err(e) => {
            let mut r = st("mock-services-behave-as-documented", 0, 1, false);
            r.notes.push(format!("python3 not runnable: {e}"));
            r
        }
    }
}
