//! `gm`: the single command-line entry point.
//!
//!   gm gen      [BAR|all|networks] [--profile full|small]
//!   gm check    [BAR|all|selftest] [--profile full|small]
//!   gm bench    [--profile full|small] [--only Bnn]
//!   gm serve    [--port 7700]
//!   gm probe
//!   gm networks
//!   gm version
//!
//! See docs/TESTING.md for what each bar measures.

mod args;

use args::Args;
use gm_bars::{BarResult, Profile, BARS};
use gm_common::GmError;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

const EXIT_NOT_IMPLEMENTED: u8 = 3;

fn repo_root() -> PathBuf {
    if let Ok(r) = std::env::var("GM_REPO") {
        return PathBuf::from(r);
    }
    let mut d = std::env::current_dir().unwrap_or_default();
    loop {
        if d.join("benchmarks").join("budgets.json").exists() {
            return d;
        }
        if !d.pop() {
            return std::env::current_dir().unwrap_or_default();
        }
    }
}

fn profile(a: &Args) -> Result<Profile, String> {
    let name = a.opt("--profile").unwrap_or("full");
    Profile::by_name(name, repo_root()).ok_or_else(|| format!("unknown profile {name:?} (use full or small)"))
}

fn usage() -> ExitCode {
    eprintln!("usage: gm <gen|check|bench|serve|probe|networks|version> [options]\n\nsee docs/TESTING.md");
    ExitCode::from(2)
}

fn fail(e: GmError) -> ExitCode {
    eprintln!("error: {e}");
    ExitCode::from(if e.is_not_implemented() { EXIT_NOT_IMPLEMENTED } else { 1 })
}

fn main() -> ExitCode {
    let a = Args::parse(std::env::args().skip(1).collect());
    match a.cmd.as_deref() {
        Some("gen") => cmd_gen(&a),
        Some("check") => cmd_check(&a),
        Some("bench") => cmd_bench(&a),
        Some("serve") => cmd_serve(&a),
        Some("probe") => {
            println!("{}", gm_probe::probe(&repo_root()).to_value().to_json());
            ExitCode::SUCCESS
        }
        Some("networks") => {
            for (name, info) in gm_catalog::scan(&repo_root().join("data").join("networks")) {
                match info {
                    Ok(i) => println!("{}", i.to_value(&name).to_json()),
                    Err(e) => println!("{name}: {e}"),
                }
            }
            ExitCode::SUCCESS
        }
        // Child process for the ledger-crash bar: ingest a slice and exit
        // abruptly at the durable write named by GM_CRASH_AT.
        Some("ledger-child") => fail(GmError::NotImplemented { task: "GM-457", what: "ledger crash child (needs crash-safe settlement)" }),
        Some("version") => {
            println!("gm {} (storage: {})", env!("CARGO_PKG_VERSION"), gm_storage::backend_name());
            ExitCode::SUCCESS
        }
        _ => usage(),
    }
}

const GEN_ORDER: &[&str] = &["networks", "agreement", "kernels", "scheduler", "faults", "verification", "ledger", "limits"];

fn cmd_gen(a: &Args) -> ExitCode {
    let p = match profile(a) {
        Ok(p) => p,
        Err(m) => {
            eprintln!("{m}");
            return ExitCode::from(2);
        }
    };
    let sel = a.pos(0).unwrap_or("all");
    let list: Vec<&str> = if sel == "all" { GEN_ORDER.to_vec() } else { vec![sel] };
    for bar in list {
        let t = std::time::Instant::now();
        if let Err(e) = gm_bars::generate(bar, &p) {
            return fail(e);
        }
        println!("gen {bar} ({}): {:.1} s", p.name, t.elapsed().as_secs_f64());
    }
    ExitCode::SUCCESS
}

fn cmd_check(a: &Args) -> ExitCode {
    let p = match profile(a) {
        Ok(p) => p,
        Err(m) => {
            eprintln!("{m}");
            return ExitCode::from(2);
        }
    };
    let sel = a.pos(0).unwrap_or("all");
    if sel == "selftest" {
        let results = gm_bars::selftest::run_all(&p);
        let mut all_ok = true;
        for r in &results {
            println!("{}", r.line());
            for n in &r.notes {
                println!("    {n}");
            }
            r.save(&p);
            all_ok &= r.ok;
        }
        let good = results.iter().filter(|r| r.ok).count();
        println!("self-tests behaving as intended: {good}/{}", results.len());
        return if all_ok { ExitCode::SUCCESS } else { ExitCode::from(1) };
    }
    let bars: Vec<&str> = if sel == "all" {
        BARS.to_vec()
    } else if let Some(b) = BARS.iter().find(|b| **b == sel) {
        vec![*b]
    } else {
        eprintln!("unknown bar {sel:?}; bars: {}", BARS.join(", "));
        return ExitCode::from(2);
    };
    let mut results: Vec<BarResult> = Vec::new();
    for bar in bars {
        let t = std::time::Instant::now();
        match gm_bars::check(bar, &p) {
            Ok(r) => {
                println!("{}   ({:.1} s)", r.line(), t.elapsed().as_secs_f64());
                for n in &r.notes {
                    println!("    {n}");
                }
                r.save(&p);
                results.push(r);
            }
            Err(e) => return fail(e),
        }
    }
    if results.len() > 1 {
        let passed = results.iter().filter(|r| r.pass == r.total && r.total > 0).count();
        println!("bars fully passing: {passed}/{}{}", results.len(), if p.eligible { "" } else { "  NOT ELIGIBLE (below full scale)" });
    }
    ExitCode::SUCCESS
}

fn cmd_bench(a: &Args) -> ExitCode {
    let p = match profile(a) {
        Ok(p) => p,
        Err(m) => {
            eprintln!("{m}");
            return ExitCode::from(2);
        }
    };
    match gm_bench::run(&p, &repo_root().join("benchmarks").join("budgets.json"), a.opt("--only")) {
        Ok(_) => ExitCode::SUCCESS,
        Err(e) => fail(e),
    }
}

fn cmd_serve(a: &Args) -> ExitCode {
    let port: u16 = match a.opt("--port").unwrap_or("7700").parse() {
        Ok(p) => p,
        Err(_) => {
            eprintln!("--port must be a number");
            return ExitCode::from(2);
        }
    };
    let repo = repo_root();
    let router = Arc::new(gm_server::routes::Router { port, static_dir: repo.join("dashboard").join("static"), data_dir: repo.join("data"), storage: gm_storage::backend_name() });
    let listener = match std::net::TcpListener::bind(("127.0.0.1", port)) {
        Ok(l) => l,
        Err(e) => return fail(e.into()),
    };
    println!("dashboard and API on http://127.0.0.1:{port}/ (loopback only)");
    let handler = Arc::new(move |req: &gm_server::http::HttpRequest| router.handle(req));
    match gm_server::http::serve_http(listener, handler) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => fail(e.into()),
    }
}
