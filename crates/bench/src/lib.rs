//! The bench harness. Reads `benchmarks/budgets.json`, measures each
//! budget it can, and reports MET / MISSED / PENDING.
//!
//! Product budgets first probe the code path they time; if that returns
//! `NotImplemented` the budget is PENDING and counts as not met. A few
//! budgets time code that exists today (the frame codec, the weight
//! loader) and meta budgets time the harness itself (the agreement
//! reference). Their limits are set where the work still has to get to.

use gm_bars::{engine, Profile};
use gm_common::json::{self, Value};
use gm_common::{GmError, GmResult};
use std::time::Instant;

pub enum Measured {
    Value(f64),
    Pending(String),
}

#[derive(Debug, Clone)]
pub struct Budget {
    pub id: String,
    pub name: String,
    pub metric: String,
    pub op: String,
    pub limit: f64,
    pub unit: String,
    pub kind: String,
}

pub fn load(path: &std::path::Path) -> GmResult<Vec<Budget>> {
    let text = std::fs::read_to_string(path)?;
    let v = json::parse(&text).map_err(|e| GmError::Invalid(e.to_string()))?;
    let num = |b: &Value| match b.get("limit") {
        Some(Value::Int(i)) => *i as f64,
        Some(Value::Float(f)) => *f,
        _ => f64::NAN,
    };
    Ok(v.get("budgets")
        .and_then(|a| a.as_arr())
        .unwrap_or(&[])
        .iter()
        .map(|b| Budget {
            id: b.str_field("id").unwrap_or("").into(),
            name: b.str_field("name").unwrap_or("").into(),
            metric: b.str_field("metric").unwrap_or("").into(),
            op: b.str_field("op").unwrap_or("<=").into(),
            limit: num(b),
            unit: b.str_field("unit").unwrap_or("").into(),
            kind: b.str_field("kind").unwrap_or("product").into(),
        })
        .collect())
}

fn pending(e: GmError) -> Measured {
    match e {
        GmError::NotImplemented { task, what } => Measured::Pending(format!("{task} ({what})")),
        other => Measured::Pending(other.to_string()),
    }
}

/// Probe the product path a budget times.
fn probe(metric: &str, p: &Profile) -> GmResult<()> {
    let scratch = p.root.join("bench-scratch");
    match metric {
        "ttft_ms" | "pipeline_tok_s" | "recovery_s" => {
            let spec = gm_pipeline::ClusterSpec { networks_dir: p.networks_dir(), net: 2, boundaries: vec![0, 2, 4, 6], spare_workers: 1, proxy: None };
            gm_pipeline::LocalCluster::launch(&spec).map(|_| ())
        }
        "scheduler_p99_ms" => gm_scheduler::Scheduler::new().place(&gm_bars::scheduler::gen::snapshot(gm_bars::SEED, 0)).map(|_| ()),
        "ledger_ingest_rate" | "settle_s" => gm_ledger::Ledger::open(&scratch, &[], 0).map(|_| ()),
        "verify_overhead" => {
            let mut rx = gm_bars::verification::reference::CountingReexec::default();
            gm_verify::verify_batch(&[], &[], &mut rx, 0.1).map(|_| ())
        }
        "provider_idle_rss_mb" => gm_provider::run_daemon(&scratch),
        "coordinator_start_s" => gm_registry::Registry::open(&scratch).map(|_| ()),
        _ => Err(GmError::Invalid(format!("unknown metric {metric}"))),
    }
}

/// Encode and decode 64 KB activation frames; GB/s of payload.
pub fn frame_codec_gbs() -> f64 {
    use gm_frame::{Decoder, Frame, Kind};
    let payload = vec![0x5au8; 64 * 1024];
    let frames = 8_000u32;
    let t = Instant::now();
    let mut wire = Vec::with_capacity(payload.len() + 64);
    let mut d = Decoder::default();
    let mut seen = 0usize;
    for i in 0..frames {
        wire.clear();
        Frame::new(Kind::Activation, 1, i, payload.clone()).encode_into(&mut wire);
        d.push(&wire);
        while let Ok(Some(f)) = d.next_frame() {
            seen += f.payload.len();
        }
    }
    std::hint::black_box(seen);
    (payload.len() as f64 * frames as f64) / t.elapsed().as_secs_f64() / 1e9
}

pub fn measure(b: &Budget, p: &Profile) -> Measured {
    let engine_metric = |m: &str| match engine::bench(p, m) {
        Ok(v) => Measured::Value(v),
        Err(e) => pending(e),
    };
    match b.metric.as_str() {
        "frame_codec_gbs" => return Measured::Value(frame_codec_gbs()),
        "weights_load_s" | "ref_rate" | "decode_tok_s" | "qmatvec_q8_gmacs" | "qmatvec_q4_gmacs" => return engine_metric(&b.metric),
        _ => {}
    }
    match probe(&b.metric, p) {
        Ok(()) => Measured::Pending(format!("{}: measurement not wired yet (GM-606)", b.metric)),
        Err(e) => pending(e),
    }
}

pub fn met(b: &Budget, v: f64) -> bool {
    match b.op.as_str() {
        "<=" => v <= b.limit,
        ">=" => v >= b.limit,
        _ => false,
    }
}

/// Run every budget, print a table, return (met, total).
pub fn run(p: &Profile, budgets_path: &std::path::Path, only: Option<&str>) -> GmResult<(usize, usize)> {
    let budgets = load(budgets_path)?;
    let mut met_n = 0;
    let mut total = 0;
    let mut rows = Vec::new();
    for b in budgets.iter().filter(|b| only.map(|o| o == b.id).unwrap_or(true)) {
        total += 1;
        let m = measure(b, p);
        let (status, shown) = match &m {
            Measured::Value(v) if met(b, *v) && p.eligible => {
                met_n += 1;
                ("MET", format!("{v:.3} {}", b.unit))
            }
            Measured::Value(v) if met(b, *v) => ("MET, NOT ELIGIBLE", format!("{v:.3} {}", b.unit)),
            Measured::Value(v) => ("MISSED", format!("{v:.3} {}", b.unit)),
            Measured::Pending(why) => ("PENDING", why.clone()),
        };
        println!("{} {:<18} {} {} {:<12} {}  [{}]", b.id, status, b.op, b.limit, b.unit, shown, b.name);
        rows.push(Value::obj(vec![("id", Value::str(b.id.clone())), ("status", Value::str(status)), ("detail", Value::str(shown))]));
    }
    println!("budgets met: {met_n}/{total}{}", if p.eligible { "" } else { "  NOT ELIGIBLE (below full scale)" });
    let dir = p.root.join("results");
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join("bench.json"), Value::Arr(rows).to_json())?;
    Ok((met_n, total))
}
