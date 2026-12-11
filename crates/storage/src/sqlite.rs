//! Minimal binding to the system SQLite library.
//!
//! Only what the runtime needs: open with flags, execute statements,
//! read one integer or text value. Prepared statements with bound
//! parameters are GM-015; until then nothing here takes untrusted text.

use gm_common::{GmError, GmResult};
use std::ffi::{c_char, c_int, c_void, CStr, CString};

#[repr(C)]
struct Sqlite3 {
    _p: [u8; 0],
}
#[repr(C)]
struct Stmt {
    _p: [u8; 0],
}

const SQLITE_OK: c_int = 0;
const SQLITE_ROW: c_int = 100;
const SQLITE_DONE: c_int = 101;
const OPEN_READWRITE: c_int = 0x02;
const OPEN_CREATE: c_int = 0x04;
const OPEN_FULLMUTEX: c_int = 0x0001_0000;

#[link(name = "sqlite3")]
extern "C" {
    fn sqlite3_open_v2(name: *const c_char, db: *mut *mut Sqlite3, flags: c_int, vfs: *const c_char) -> c_int;
    fn sqlite3_close_v2(db: *mut Sqlite3) -> c_int;
    fn sqlite3_exec(
        db: *mut Sqlite3,
        sql: *const c_char,
        cb: Option<extern "C" fn(*mut c_void, c_int, *mut *mut c_char, *mut *mut c_char) -> c_int>,
        arg: *mut c_void,
        err: *mut *mut c_char,
    ) -> c_int;
    fn sqlite3_free(p: *mut c_void);
    fn sqlite3_errmsg(db: *mut Sqlite3) -> *const c_char;
    fn sqlite3_prepare_v2(db: *mut Sqlite3, sql: *const c_char, n: c_int, st: *mut *mut Stmt, tail: *mut *const c_char) -> c_int;
    fn sqlite3_step(st: *mut Stmt) -> c_int;
    fn sqlite3_column_int64(st: *mut Stmt, col: c_int) -> i64;
    fn sqlite3_column_text(st: *mut Stmt, col: c_int) -> *const u8;
    fn sqlite3_finalize(st: *mut Stmt) -> c_int;
    fn sqlite3_libversion() -> *const c_char;
}

pub struct Connection {
    db: *mut Sqlite3,
}

// SAFETY: opened with SQLITE_OPEN_FULLMUTEX (serialized mode), so the
// library itself serialises calls on this handle.
unsafe impl Send for Connection {}
unsafe impl Sync for Connection {}

pub fn library_version() -> String {
    // SAFETY: sqlite3_libversion returns a static NUL-terminated string.
    unsafe { CStr::from_ptr(sqlite3_libversion()) }.to_string_lossy().into_owned()
}

impl Connection {
    pub fn open(path: &str) -> GmResult<Connection> {
        let c = CString::new(path).map_err(|_| GmError::Invalid("path contains NUL".into()))?;
        let mut db = std::ptr::null_mut();
        // SAFETY: valid C string and out-pointer; flags are documented constants.
        let rc = unsafe { sqlite3_open_v2(c.as_ptr(), &mut db, OPEN_READWRITE | OPEN_CREATE | OPEN_FULLMUTEX, std::ptr::null()) };
        let conn = Connection { db };
        if rc != SQLITE_OK {
            return Err(GmError::Storage(conn.errmsg()));
        }
        Ok(conn)
    }

    fn errmsg(&self) -> String {
        if self.db.is_null() {
            return "out of memory".into();
        }
        // SAFETY: db is a live handle; errmsg returns a NUL-terminated string owned by SQLite.
        unsafe { CStr::from_ptr(sqlite3_errmsg(self.db)) }.to_string_lossy().into_owned()
    }

    /// Run one or more trusted SQL statements (schema, pragmas).
    pub fn exec(&self, sql: &str) -> GmResult<()> {
        let c = CString::new(sql).map_err(|_| GmError::Invalid("sql contains NUL".into()))?;
        let mut err: *mut c_char = std::ptr::null_mut();
        // SAFETY: valid handle and C string; err is freed below with sqlite3_free.
        let rc = unsafe { sqlite3_exec(self.db, c.as_ptr(), None, std::ptr::null_mut(), &mut err) };
        if rc != SQLITE_OK {
            let msg = if err.is_null() {
                self.errmsg()
            } else {
                // SAFETY: err was allocated by SQLite and is NUL-terminated.
                let m = unsafe { CStr::from_ptr(err) }.to_string_lossy().into_owned();
                unsafe { sqlite3_free(err as *mut c_void) };
                m
            };
            return Err(GmError::Storage(msg));
        }
        Ok(())
    }

    fn first_row<T>(&self, sql: &str, read: impl FnOnce(*mut Stmt) -> T) -> GmResult<Option<T>> {
        let c = CString::new(sql).map_err(|_| GmError::Invalid("sql contains NUL".into()))?;
        let mut st = std::ptr::null_mut();
        // SAFETY: valid handle, C string, out-pointer.
        let rc = unsafe { sqlite3_prepare_v2(self.db, c.as_ptr(), -1, &mut st, std::ptr::null_mut()) };
        if rc != SQLITE_OK {
            return Err(GmError::Storage(self.errmsg()));
        }
        // SAFETY: st is a prepared statement; finalized on every path.
        let step = unsafe { sqlite3_step(st) };
        let out = match step {
            SQLITE_ROW => Ok(Some(read(st))),
            SQLITE_DONE => Ok(None),
            _ => Err(GmError::Storage(self.errmsg())),
        };
        unsafe { sqlite3_finalize(st) };
        out
    }

    pub fn query_i64(&self, sql: &str) -> GmResult<Option<i64>> {
        // SAFETY: column 0 of a row-positioned statement.
        self.first_row(sql, |st| unsafe { sqlite3_column_int64(st, 0) })
    }

    pub fn query_text(&self, sql: &str) -> GmResult<Option<String>> {
        self.first_row(sql, |st| {
            // SAFETY: column text is valid until the next step/finalize; copied immediately.
            let p = unsafe { sqlite3_column_text(st, 0) };
            if p.is_null() {
                String::new()
            } else {
                unsafe { CStr::from_ptr(p as *const c_char) }.to_string_lossy().into_owned()
            }
        })
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        if !self.db.is_null() {
            // SAFETY: closing a handle we own exactly once.
            unsafe { sqlite3_close_v2(self.db) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smoke() {
        let c = Connection::open(":memory:").unwrap();
        c.exec("CREATE TABLE t(a INTEGER); INSERT INTO t VALUES (2),(40);").unwrap();
        assert_eq!(c.query_i64("SELECT sum(a) FROM t").unwrap(), Some(42));
        assert_eq!(c.query_text("SELECT 'ok'").unwrap().as_deref(), Some("ok"));
        assert!(c.exec("SELECT * FROM missing").is_err());
        assert!(!library_version().is_empty());
    }
}
