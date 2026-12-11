//! The binary frame protocol spoken between the coordinator, workers and
//! provider daemons (docs/SPEC.md section 8).
//!
//! Every frame is a fixed 24-byte header followed by a payload:
//!
//! ```text
//! offset size field
//!  0     2    magic   b"GM"
//!  2     1    version 1
//!  3     1    kind    (see Kind; unknown kinds are rejected)
//!  4     2    flags   (bit 0: last frame of a stream; other bits must be 0)
//!  6     2    reserved, must be 0
//!  8     4    stream  session or job identifier
//! 12     4    seq     per-stream sequence number
//! 16     4    len     payload length in bytes
//! 20     4    check   first 4 bytes of SHA-256(header[0..20] ++ payload)
//! ```
//!
//! All integers are little-endian. A decoder that hits a bad frame returns
//! an error and the connection must be closed: there is no resync, because
//! a peer that sends one malformed frame is not trusted to send more.
//! There is no frame kind that carries a command line or script, so a
//! provider never runs anything it was not built to run (PRV-008).

pub mod tensor;

use gm_common::sha256;

pub const MAGIC: [u8; 2] = *b"GM";
pub const VERSION: u8 = 1;
pub const HEADER_LEN: usize = 24;
pub const DEFAULT_MAX_PAYLOAD: usize = 16 << 20;
pub const FLAG_LAST: u16 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind {
    Hello = 1,
    HelloAck = 2,
    LoadShard = 3,
    ShardReady = 4,
    Activation = 5,
    Tokens = 6,
    Heartbeat = 7,
    Cancel = 8,
    Error = 9,
    Drain = 10,
    Stop = 11,
    Usage = 12,
}

impl Kind {
    pub fn from_u8(v: u8) -> Option<Kind> {
        use Kind::*;
        Some(match v {
            1 => Hello,
            2 => HelloAck,
            3 => LoadShard,
            4 => ShardReady,
            5 => Activation,
            6 => Tokens,
            7 => Heartbeat,
            8 => Cancel,
            9 => Error,
            10 => Drain,
            11 => Stop,
            12 => Usage,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub kind: Kind,
    pub flags: u16,
    pub stream: u32,
    pub seq: u32,
    pub payload: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrameError {
    BadMagic,
    BadVersion(u8),
    UnknownKind(u8),
    BadFlags(u16),
    Reserved,
    TooLarge(usize),
    Checksum,
}

impl std::fmt::Display for FrameError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FrameError::BadMagic => write!(f, "bad magic"),
            FrameError::BadVersion(v) => write!(f, "unsupported version {v}"),
            FrameError::UnknownKind(k) => write!(f, "unknown frame kind {k}"),
            FrameError::BadFlags(x) => write!(f, "undefined flag bits {x:#06x}"),
            FrameError::Reserved => write!(f, "reserved field is not zero"),
            FrameError::TooLarge(n) => write!(f, "payload of {n} bytes exceeds the limit"),
            FrameError::Checksum => write!(f, "checksum mismatch"),
        }
    }
}

impl std::error::Error for FrameError {}

fn check(header20: &[u8], payload: &[u8]) -> [u8; 4] {
    let mut h = sha256::Sha256::new();
    h.update(header20);
    h.update(payload);
    let d = h.finish();
    [d[0], d[1], d[2], d[3]]
}

impl Frame {
    pub fn new(kind: Kind, stream: u32, seq: u32, payload: Vec<u8>) -> Frame {
        Frame { kind, flags: 0, stream, seq, payload }
    }

    pub fn last(mut self) -> Frame {
        self.flags |= FLAG_LAST;
        self
    }

    /// Append the encoded frame to `out`.
    pub fn encode_into(&self, out: &mut Vec<u8>) {
        let start = out.len();
        out.extend_from_slice(&MAGIC);
        out.push(VERSION);
        out.push(self.kind as u8);
        out.extend_from_slice(&self.flags.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&self.stream.to_le_bytes());
        out.extend_from_slice(&self.seq.to_le_bytes());
        out.extend_from_slice(&(self.payload.len() as u32).to_le_bytes());
        let c = check(&out[start..start + 20], &self.payload);
        out.extend_from_slice(&c);
        out.extend_from_slice(&self.payload);
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut v = Vec::with_capacity(HEADER_LEN + self.payload.len());
        self.encode_into(&mut v);
        v
    }
}

/// Validate a header. Returns (kind, flags, stream, seq, len).
fn parse_header(h: &[u8], max_payload: usize) -> Result<(Kind, u16, u32, u32, usize), FrameError> {
    if h[0..2] != MAGIC {
        return Err(FrameError::BadMagic);
    }
    if h[2] != VERSION {
        return Err(FrameError::BadVersion(h[2]));
    }
    let kind = Kind::from_u8(h[3]).ok_or(FrameError::UnknownKind(h[3]))?;
    let flags = u16::from_le_bytes([h[4], h[5]]);
    if flags & !FLAG_LAST != 0 {
        return Err(FrameError::BadFlags(flags));
    }
    if h[6] != 0 || h[7] != 0 {
        return Err(FrameError::Reserved);
    }
    let stream = u32::from_le_bytes([h[8], h[9], h[10], h[11]]);
    let seq = u32::from_le_bytes([h[12], h[13], h[14], h[15]]);
    let len = u32::from_le_bytes([h[16], h[17], h[18], h[19]]) as usize;
    if len > max_payload {
        return Err(FrameError::TooLarge(len));
    }
    Ok((kind, flags, stream, seq, len))
}

/// Incremental decoder for a byte stream (one per connection).
pub struct Decoder {
    buf: Vec<u8>,
    start: usize,
    max_payload: usize,
    failed: bool,
}

impl Default for Decoder {
    fn default() -> Self {
        Decoder::new(DEFAULT_MAX_PAYLOAD)
    }
}

impl Decoder {
    pub fn new(max_payload: usize) -> Decoder {
        Decoder { buf: Vec::new(), start: 0, max_payload, failed: false }
    }

    pub fn push(&mut self, bytes: &[u8]) {
        if self.start > 0 && self.start * 2 >= self.buf.len() {
            self.buf.drain(..self.start);
            self.start = 0;
        }
        self.buf.extend_from_slice(bytes);
    }

    /// Bytes received but not yet returned as frames.
    pub fn buffered(&self) -> usize {
        self.buf.len() - self.start
    }

    /// The next complete frame, `Ok(None)` if more bytes are needed. After
    /// an error every later call returns the same kind of failure.
    pub fn next_frame(&mut self) -> Result<Option<Frame>, FrameError> {
        if self.failed {
            return Err(FrameError::Checksum);
        }
        let avail = &self.buf[self.start..];
        if avail.len() < HEADER_LEN {
            return Ok(None);
        }
        let (kind, flags, stream, seq, len) = parse_header(&avail[..HEADER_LEN], self.max_payload).inspect_err(|_| self.failed = true)?;
        if avail.len() < HEADER_LEN + len {
            return Ok(None);
        }
        let payload = &avail[HEADER_LEN..HEADER_LEN + len];
        if check(&avail[..20], payload) != avail[20..24] {
            self.failed = true;
            return Err(FrameError::Checksum);
        }
        let frame = Frame { kind, flags, stream, seq, payload: payload.to_vec() };
        self.start += HEADER_LEN + len;
        Ok(Some(frame))
    }
}

/// Decode exactly one frame from a complete buffer.
pub fn decode_one(bytes: &[u8]) -> Result<(Frame, usize), FrameError> {
    let mut d = Decoder::new(DEFAULT_MAX_PAYLOAD);
    d.push(bytes);
    match d.next_frame()? {
        Some(f) => {
            let used = bytes.len() - d.buffered();
            Ok((f, used))
        }
        None => Err(FrameError::TooLarge(bytes.len())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gm_common::rng::Rng;

    #[test]
    fn round_trip_and_streaming() {
        let frames: Vec<Frame> = (0..50u32).map(|i| Frame::new(Kind::Activation, 7, i, vec![i as u8; i as usize * 13])).collect();
        let mut wire = Vec::new();
        for f in &frames {
            f.encode_into(&mut wire);
        }
        // Feed in awkward chunk sizes.
        let mut d = Decoder::default();
        let mut got = Vec::new();
        let mut rng = Rng::new(1);
        let mut i = 0;
        while i < wire.len() {
            let n = (rng.below(40) as usize + 1).min(wire.len() - i);
            d.push(&wire[i..i + n]);
            i += n;
            while let Some(f) = d.next_frame().unwrap() {
                got.push(f);
            }
        }
        assert_eq!(got, frames);
        assert_eq!(d.buffered(), 0);
    }

    #[test]
    fn rejects_every_single_byte_corruption() {
        let wire = Frame::new(Kind::Tokens, 3, 9, b"hello tokens".to_vec()).last().encode();
        for i in 0..wire.len() {
            for bit in 0..8 {
                let mut bad = wire.clone();
                bad[i] ^= 1 << bit;
                // Corrupting the length field can make the frame look
                // incomplete; that must not decode either.
                assert!(decode_one(&bad).is_err(), "byte {i} bit {bit} accepted");
            }
        }
    }

    #[test]
    fn limits_and_unknown_kinds() {
        let mut wire = Frame::new(Kind::Hello, 0, 0, vec![]).encode();
        wire[3] = 200;
        assert_eq!(decode_one(&wire).unwrap_err(), FrameError::UnknownKind(200));
        let big = Frame::new(Kind::Activation, 0, 0, vec![0; 2048]).encode();
        let mut d = Decoder::new(1024);
        d.push(&big);
        assert_eq!(d.next_frame().unwrap_err(), FrameError::TooLarge(2048));
        assert!(d.next_frame().is_err(), "decoder stays failed");
    }

    /// Golden vectors shared with the C++ codec (GM-011). If this test
    /// fails, the wire format changed: bump VERSION instead.
    #[test]
    fn golden_vectors() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/frames/golden.txt");
        let text = std::fs::read_to_string(path).expect("fixtures/frames/golden.txt");
        let mut n = 0;
        for line in text.lines().filter(|l| !l.starts_with('#') && !l.is_empty()) {
            let (name, hex) = line.split_once(' ').expect("name hex");
            let f = golden(name).expect("known vector");
            assert_eq!(gm_common::hex::encode(&f.encode()), hex, "vector {name}");
            n += 1;
        }
        assert_eq!(n, GOLDEN.len());
    }

    pub const GOLDEN: &[&str] = &["hello", "activation", "tokens-last", "empty-heartbeat"];

    pub fn golden(name: &str) -> Option<Frame> {
        Some(match name {
            "hello" => Frame::new(Kind::Hello, 0, 0, b"greekermesh/1".to_vec()),
            "activation" => Frame::new(Kind::Activation, 42, 7, crate::tensor::Tensor::f32(vec![2, 2], &[1.0, -2.5, 0.0, 3.25]).encode()),
            "tokens-last" => Frame::new(Kind::Tokens, 42, 8, crate::tensor::Tensor::tokens(&[5, 900, 65535]).encode()).last(),
            "empty-heartbeat" => Frame::new(Kind::Heartbeat, 1, 4_000_000_000, vec![]),
            _ => return None,
        })
    }

    #[test]
    #[ignore]
    fn print_golden() {
        for n in GOLDEN {
            println!("{n} {}", gm_common::hex::encode(&golden(n).unwrap().encode()));
        }
    }
}
