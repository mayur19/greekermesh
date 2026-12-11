//! Shared building blocks: a small JSON module, SHA-256, a seeded random
//! number generator, the common error type and a few helpers. Everything
//! here is std-only so the whole workspace builds offline.

pub mod error;
pub mod hex;
pub mod json;
pub mod rng;
pub mod sha256;
pub mod timing;

pub use error::{GmError, GmResult};
