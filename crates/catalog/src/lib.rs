//! The network catalog (docs/SPEC.md section 10.3).
//!
//! Done: a Rust reader for the GMW1 weight-file header, directory and
//! hashes (the format is defined by the engine; see engine/include/gm/weights.h),
//! used to describe locally generated networks and their per-layer memory.
//! Pending: registration with signed manifests and licence fields
//! (GM-257, GM-258, GM-614).

use gm_common::json::Value;
use gm_common::{hex, sha256, GmError, GmResult};

pub const HEADER: usize = 64;
pub const DIR_ENTRY: usize = 96;
pub const TRAILER: usize = 32;

#[derive(Debug, Clone, PartialEq)]
pub struct TensorEntry {
    pub name: String,
    pub dtype: u32,
    pub rows: u32,
    pub cols: u32,
    pub offset: u64,
    pub nbytes: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NetworkInfo {
    pub vocab: u32,
    pub d_model: u32,
    pub n_layers: u32,
    pub n_heads: u32,
    pub d_ff: u32,
    pub max_seq: u32,
    pub seed: u64,
    pub tensors: Vec<TensorEntry>,
    pub file_sha256: String,
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().expect("4 bytes"))
}
fn u64_at(b: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(b[at..at + 8].try_into().expect("8 bytes"))
}

fn expected_bytes(dtype: u32, rows: u32, cols: u32) -> Option<u64> {
    let (r, c) = (rows as u64, cols as u64);
    match dtype {
        0 => Some(r * c * 4),
        1 if c % 32 == 0 => Some(r * (c / 32) * 36),
        2 if c % 32 == 0 => Some(r * (c / 32) * 20),
        _ => None,
    }
}

/// Parse and fully verify a GMW1 file: trailer hash, every directory
/// entry's bounds, size and hash, and no overlaps.
pub fn read_info(bytes: &[u8]) -> GmResult<NetworkInfo> {
    let bad = |m: &str| GmError::Invalid(format!("weight file: {m}"));
    if bytes.len() < HEADER + TRAILER {
        return Err(bad("too short"));
    }
    if &bytes[0..8] != b"GMW1\0\0\0\0" {
        return Err(bad("bad magic"));
    }
    if u32_at(bytes, 8) != 1 {
        return Err(bad("unsupported version"));
    }
    let body = bytes.len() - TRAILER;
    if sha256::digest(&bytes[..body])[..] != bytes[body..] {
        return Err(bad("trailer hash mismatch"));
    }
    let n = u32_at(bytes, 40) as usize;
    if n > 4096 {
        return Err(bad("too many tensors"));
    }
    let dir_end = HEADER + n * DIR_ENTRY;
    if dir_end > body {
        return Err(bad("directory runs past the end"));
    }
    let mut tensors = Vec::with_capacity(n);
    for i in 0..n {
        let e = HEADER + i * DIR_ENTRY;
        let raw = &bytes[e..e + 32];
        let len = raw.iter().position(|b| *b == 0).ok_or_else(|| bad("unterminated tensor name"))?;
        let name = std::str::from_utf8(&raw[..len]).map_err(|_| bad("tensor name is not UTF-8"))?.to_string();
        let t = TensorEntry { name, dtype: u32_at(bytes, e + 32), rows: u32_at(bytes, e + 36), cols: u32_at(bytes, e + 40), offset: u64_at(bytes, e + 48), nbytes: u64_at(bytes, e + 56) };
        if expected_bytes(t.dtype, t.rows, t.cols) != Some(t.nbytes) {
            return Err(bad(&format!("size mismatch in {}", t.name)));
        }
        if t.offset % 64 != 0 || (t.offset as usize) < dir_end || t.offset > body as u64 || t.nbytes > body as u64 - t.offset {
            return Err(bad(&format!("bad offset in {}", t.name)));
        }
        let data = &bytes[t.offset as usize..(t.offset + t.nbytes) as usize];
        if sha256::digest(data)[..] != bytes[e + 64..e + 96] {
            return Err(bad(&format!("hash mismatch in {}", t.name)));
        }
        tensors.push(t);
    }
    let mut spans: Vec<(u64, u64)> = tensors.iter().map(|t| (t.offset, t.offset + t.nbytes)).collect();
    spans.sort_unstable();
    if spans.windows(2).any(|w| w[1].0 < w[0].1) {
        return Err(bad("overlapping tensors"));
    }
    Ok(NetworkInfo {
        vocab: u32_at(bytes, 16),
        d_model: u32_at(bytes, 20),
        n_layers: u32_at(bytes, 24),
        n_heads: u32_at(bytes, 28),
        d_ff: u32_at(bytes, 32),
        max_seq: u32_at(bytes, 36),
        seed: u64_at(bytes, 44),
        tensors,
        file_sha256: hex::encode(&sha256::digest(bytes)),
    })
}

impl NetworkInfo {
    /// Bytes of weights each layer needs, in layer order. The scheduler
    /// uses this to check a provider's memory before placing a shard.
    pub fn layer_bytes(&self) -> Vec<u64> {
        (0..self.n_layers)
            .map(|l| {
                let p = format!("l{l}.");
                self.tensors.iter().filter(|t| t.name.starts_with(&p)).map(|t| t.nbytes).sum()
            })
            .collect()
    }

    pub fn to_value(&self, name: &str) -> Value {
        Value::obj(vec![
            ("name", Value::str(name)),
            ("vocab", Value::Int(self.vocab as i64)),
            ("d_model", Value::Int(self.d_model as i64)),
            ("layers", Value::Int(self.n_layers as i64)),
            ("heads", Value::Int(self.n_heads as i64)),
            ("d_ff", Value::Int(self.d_ff as i64)),
            ("max_seq", Value::Int(self.max_seq as i64)),
            ("tensors", Value::Int(self.tensors.len() as i64)),
            ("layer_bytes", Value::Arr(self.layer_bytes().into_iter().map(|b| Value::Int(b as i64)).collect())),
            ("sha256", Value::str(self.file_sha256.clone())),
        ])
    }
}

/// List the networks under `dir` (files named `*.gmw`), verified.
pub fn scan(dir: &std::path::Path) -> Vec<(String, GmResult<NetworkInfo>)> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else { return out };
    let mut paths: Vec<_> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().and_then(|x| x.to_str()) == Some("gmw")).collect();
    paths.sort();
    for p in paths {
        let name = p.file_stem().and_then(|s| s.to_str()).unwrap_or("?").to_string();
        let info = std::fs::read(&p).map_err(GmError::from).and_then(|b| read_info(&b));
        out.push((name, info));
    }
    out
}

/// A signed catalog entry: network hash, licence, layer layout (GM-258).
pub fn register(_info: &NetworkInfo, _licence: &str) -> GmResult<()> {
    Err(GmError::not_implemented("GM-258", "network catalog registration"))
}

/// Check a manifest signature against the operator's public key (GM-257).
pub fn verify_manifest(_manifest: &[u8], _signature: &[u8]) -> GmResult<()> {
    Err(GmError::not_implemented("GM-257", "public-key manifest signatures"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    #[test]
    fn rejects_garbage() {
        assert!(read_info(b"short").is_err());
        let mut b = vec![0u8; 200];
        b[..8].copy_from_slice(b"GMW1\0\0\0\0");
        assert!(read_info(&b).is_err());
    }

    /// Runs against the generated networks when they exist (`gm gen networks`).
    #[test]
    fn reads_generated_networks() {
        let dir = repo().join("data/networks");
        for (name, info) in scan(&dir) {
            let info = info.unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(info.layer_bytes().len(), info.n_layers as usize);
            let pins = std::fs::read_to_string(repo().join("fixtures/networks.txt")).unwrap();
            assert!(pins.contains(&format!("{name} {}", info.file_sha256)), "{name} hash not pinned");
        }
    }
}
