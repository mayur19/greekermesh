//! The error type shared by every crate.
//!
//! `NotImplemented` always carries the task ID from `docs/TASKS.md` that
//! will make the call work. A test checks that every ID used in the code
//! exists in that file.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GmError {
    /// The feature is planned but not built yet.
    NotImplemented { task: &'static str, what: &'static str },
    /// Input failed validation at a boundary.
    Invalid(String),
    /// The operation was refused by policy, capability or isolation checks.
    Denied(String),
    /// A version or idempotency conflict.
    Conflict(String),
    /// Something was not found.
    NotFound(String),
    /// Underlying I/O failed.
    Io(String),
    /// A storage engine error.
    Storage(String),
}

pub type GmResult<T> = Result<T, GmError>;

impl GmError {
    pub fn not_implemented(task: &'static str, what: &'static str) -> Self {
        GmError::NotImplemented { task, what }
    }

    pub fn is_not_implemented(&self) -> bool {
        matches!(self, GmError::NotImplemented { .. })
    }

    /// A short machine-readable code used in API responses.
    pub fn code(&self) -> &'static str {
        match self {
            GmError::NotImplemented { .. } => "not_implemented",
            GmError::Invalid(_) => "invalid",
            GmError::Denied(_) => "denied",
            GmError::Conflict(_) => "conflict",
            GmError::NotFound(_) => "not_found",
            GmError::Io(_) => "io",
            GmError::Storage(_) => "storage",
        }
    }
}

impl fmt::Display for GmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GmError::NotImplemented { task, what } => {
                write!(f, "not implemented: {what} (see {task} in docs/TASKS.md)")
            }
            GmError::Invalid(m) => write!(f, "invalid: {m}"),
            GmError::Denied(m) => write!(f, "denied: {m}"),
            GmError::Conflict(m) => write!(f, "conflict: {m}"),
            GmError::NotFound(m) => write!(f, "not found: {m}"),
            GmError::Io(m) => write!(f, "io: {m}"),
            GmError::Storage(m) => write!(f, "storage: {m}"),
        }
    }
}

impl std::error::Error for GmError {}

impl From<std::io::Error> for GmError {
    fn from(e: std::io::Error) -> Self {
        GmError::Io(e.to_string())
    }
}
