//! Persistence for the control plane.
//!
//! * [`sqlite`]: a hand-written binding to the system SQLite library
//!   (feature `sqlite`, on by default). Only open/exec/scalar queries are
//!   done; the schema and migrations are GM-509.
//! * [`journal`]: a framed append-only file journal with torn-tail
//!   recovery (done). It is the fallback when SQLite is not available and
//!   the building block for ledger crash tests.

pub mod journal;
#[cfg(feature = "sqlite")]
pub mod sqlite;

use gm_common::{GmError, GmResult};

/// The control-plane schema: nodes, networks, sessions, usage, ledger
/// postings, settlements, fraud cases (GM-509).
pub fn open_control_db(_path: &std::path::Path) -> GmResult<()> {
    Err(GmError::not_implemented("GM-509", "SQLite schema and migrations for the control plane"))
}

/// Journal-backed store used when SQLite is missing (GM-510).
pub fn open_journal_store(_dir: &std::path::Path) -> GmResult<()> {
    Err(GmError::not_implemented("GM-510", "journal-backed store fallback"))
}

/// Which backend this build can use.
pub fn backend_name() -> &'static str {
    if cfg!(feature = "sqlite") {
        "sqlite (system library)"
    } else {
        "file journal (built without sqlite)"
    }
}
