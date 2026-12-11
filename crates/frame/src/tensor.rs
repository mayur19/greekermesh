//! Tensor payloads carried in Activation and Tokens frames.
//!
//! ```text
//! dtype u8 (0 = f32, 2 = u32 tokens)   ndim u8 (1..=4)   reserved u16 = 0
//! dims  u32 x ndim
//! data  little-endian elements, exactly prod(dims) of them
//! ```

pub const DTYPE_F32: u8 = 0;
pub const DTYPE_TOKENS: u8 = 2;
pub const MAX_DIMS: usize = 4;
pub const MAX_ELEMENTS: usize = 4 << 20;

#[derive(Debug, Clone, PartialEq)]
pub struct Tensor {
    pub dtype: u8,
    pub dims: Vec<u32>,
    pub data: Vec<u8>,
}

impl Tensor {
    pub fn f32(dims: Vec<u32>, values: &[f32]) -> Tensor {
        Tensor { dtype: DTYPE_F32, dims, data: values.iter().flat_map(|v| v.to_le_bytes()).collect() }
    }

    pub fn tokens(values: &[u32]) -> Tensor {
        Tensor { dtype: DTYPE_TOKENS, dims: vec![values.len() as u32], data: values.iter().flat_map(|v| v.to_le_bytes()).collect() }
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(4 + 4 * self.dims.len() + self.data.len());
        out.push(self.dtype);
        out.push(self.dims.len() as u8);
        out.extend_from_slice(&[0, 0]);
        for d in &self.dims {
            out.extend_from_slice(&d.to_le_bytes());
        }
        out.extend_from_slice(&self.data);
        out
    }

    pub fn decode(b: &[u8]) -> Result<Tensor, String> {
        if b.len() < 4 {
            return Err("tensor header too short".into());
        }
        let (dtype, ndim) = (b[0], b[1] as usize);
        if dtype != DTYPE_F32 && dtype != DTYPE_TOKENS {
            return Err(format!("unknown tensor dtype {dtype}"));
        }
        if ndim == 0 || ndim > MAX_DIMS {
            return Err(format!("bad dimension count {ndim}"));
        }
        if b[2] != 0 || b[3] != 0 {
            return Err("reserved bytes not zero".into());
        }
        let head = 4 + 4 * ndim;
        if b.len() < head {
            return Err("dims truncated".into());
        }
        let dims: Vec<u32> = (0..ndim).map(|i| u32::from_le_bytes(b[4 + 4 * i..8 + 4 * i].try_into().expect("4 bytes"))).collect();
        let mut n: usize = 1;
        for d in &dims {
            n = n.checked_mul(*d as usize).filter(|n| *n <= MAX_ELEMENTS).ok_or("tensor too large")?;
        }
        if b.len() - head != n * 4 {
            return Err(format!("expected {} data bytes, found {}", n * 4, b.len() - head));
        }
        Ok(Tensor { dtype, dims, data: b[head..].to_vec() })
    }

    pub fn as_f32(&self) -> Option<Vec<f32>> {
        (self.dtype == DTYPE_F32).then(|| self.data.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().expect("4"))).collect())
    }

    pub fn as_tokens(&self) -> Option<Vec<u32>> {
        (self.dtype == DTYPE_TOKENS).then(|| self.data.chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().expect("4"))).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let t = Tensor::f32(vec![2, 3], &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
        let back = Tensor::decode(&t.encode()).unwrap();
        assert_eq!(back.as_f32().unwrap(), vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
        assert_eq!(Tensor::decode(&Tensor::tokens(&[1, 2]).encode()).unwrap().as_tokens().unwrap(), vec![1, 2]);
    }

    #[test]
    fn rejects_bad_shapes() {
        let mut b = Tensor::f32(vec![2, 2], &[0.0; 4]).encode();
        b.pop();
        assert!(Tensor::decode(&b).is_err());
        let huge = [0u8, 2, 0, 0, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff];
        assert!(Tensor::decode(&huge).is_err());
        assert!(Tensor::decode(&[0, 0, 0, 0]).is_err());
        assert!(Tensor::decode(&[7, 1, 0, 0, 0, 0, 0, 0]).is_err());
    }
}
