//! Score the product ledger.

use super::gen::{self, Shape};
use crate::io;
use crate::{BarResult, Profile, SEED};
use gm_common::{GmError, GmResult};
use gm_ledger::Ledger;

pub fn run(p: &Profile) -> GmResult<BarResult> {
    let sh = Shape::of(p);
    let (_, want) = io::read_answers(&gen::decisions_path(p), gen::TAG_DECISIONS, SEED)?;
    let (nw, wbody) = io::read_answers(&gen::windows_path(p), gen::TAG_WINDOWS, SEED)?;
    if want.len() as u64 != sh.events || nw != sh.windows {
        return Err(GmError::Invalid("ledger answers do not match the profile; run `gm gen ledger`".into()));
    }
    let digests: Vec<&[u8]> = wbody.chunks_exact(40).map(|c| &c[..32]).collect();
    let mut res = BarResult::new("ledger", p, sh.events);
    let dir = p.dir("ledger").join("product");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir)?;
    let mut ledger = match Ledger::open(&dir, &gen::terms(SEED, &sh), sh.providers) {
        Ok(l) => l,
        Err(e) => {
            res.block(&e);
            return Ok(res);
        }
    };
    let mut window_hits = 0u64;
    for i in 0..sh.events {
        let e = gen::event(SEED, i, &sh);
        let d = ledger.ingest(&e);
        match d {
            Ok(d) if d as u8 == want[i as usize] => window_hits += 1,
            Ok(_) => {}
            Err(err) => {
                res.block(&err);
                return Ok(res);
            }
        }
        if i + 1 == sh.events || sh.window_of(i + 1) != e.window {
            let ok = ledger.close_window(e.window).map(|r| r.digest[..] == *digests[e.window as usize]);
            match ok {
                Ok(true) => res.pass += window_hits,
                Ok(false) => res.notes.push(format!("window {} digest differs", e.window)),
                Err(err) => {
                    res.block(&err);
                    return Ok(res);
                }
            }
            window_hits = 0;
        }
    }
    Ok(res)
}
