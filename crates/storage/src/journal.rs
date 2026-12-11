//! Framed append-only journal.
//!
//! Frame: `len: u32 LE | check: first 8 bytes of SHA-256(payload) | payload`.
//! On open, frames are read until the first short or bad frame; the file
//! is truncated there. So a crash mid-append loses at most the frame being
//! written, and never yields a half-written record.

use gm_common::sha256;
use gm_common::GmResult;
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

pub const MAX_FRAME: usize = 64 << 20;
const HEADER: usize = 12;

pub struct Journal {
    file: File,
    len: u64,
}

pub fn frame(payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(HEADER + payload.len());
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(&sha256::digest(payload)[..8]);
    out.extend_from_slice(payload);
    out
}

/// Parse frames from bytes. Returns the payloads and the length of the
/// valid prefix.
pub fn parse_frames(bytes: &[u8]) -> (Vec<Vec<u8>>, usize) {
    let mut out = Vec::new();
    let mut i = 0usize;
    while i + HEADER <= bytes.len() {
        let n = u32::from_le_bytes(bytes[i..i + 4].try_into().expect("4 bytes")) as usize;
        if n > MAX_FRAME || i + HEADER + n > bytes.len() {
            break;
        }
        let payload = &bytes[i + HEADER..i + HEADER + n];
        if sha256::digest(payload)[..8] != bytes[i + 4..i + 12] {
            break;
        }
        out.push(payload.to_vec());
        i += HEADER + n;
    }
    (out, i)
}

impl Journal {
    /// Open or create, recovering the valid prefix.
    pub fn open(path: &Path) -> GmResult<(Journal, Vec<Vec<u8>>)> {
        let mut file = OpenOptions::new().read(true).write(true).create(true).truncate(false).open(path)?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        let (records, valid) = parse_frames(&bytes);
        if valid < bytes.len() {
            file.set_len(valid as u64)?;
            file.sync_all()?;
        }
        file.seek(SeekFrom::Start(valid as u64))?;
        Ok((Journal { file, len: valid as u64 }, records))
    }

    pub fn append(&mut self, payload: &[u8], sync: bool) -> GmResult<u64> {
        let f = frame(payload);
        self.file.write_all(&f)?;
        if sync {
            self.file.sync_data()?;
        }
        self.len += f.len() as u64;
        Ok(self.len)
    }

    pub fn len(&self) -> u64 {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_cut_point_recovers_a_prefix() {
        let payloads: Vec<Vec<u8>> = (0..20u8).map(|i| vec![i; i as usize * 3 + 1]).collect();
        let mut all = Vec::new();
        let mut ends = vec![0usize];
        for p in &payloads {
            all.extend(frame(p));
            ends.push(all.len());
        }
        for cut in 0..=all.len() {
            let (recs, valid) = parse_frames(&all[..cut]);
            let whole = ends.iter().filter(|e| **e <= cut).count() - 1;
            assert_eq!(recs.len(), whole);
            assert_eq!(valid, ends[whole]);
            assert_eq!(&recs[..], &payloads[..whole]);
        }
    }

    #[test]
    fn flipped_byte_stops_recovery() {
        let mut all = frame(b"one");
        all.extend(frame(b"two"));
        let n = all.len();
        all[n - 1] ^= 1;
        assert_eq!(parse_frames(&all).0, vec![b"one".to_vec()]);
    }
}
