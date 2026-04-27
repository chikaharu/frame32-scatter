//! Minimal `Frame32` (1024-bit / 32×u32) container with diagonal CRC-32C.
//!
//! This is a self-contained subset of the `Frame32` type used by the
//! upstream `tren-crc` runtime. The research-layer modules in this crate
//! only need the wire-level container plus its diagonal CRC operations
//! (`update_crc`, `verify_crc`, `to_bytes`, `from_bytes`); op codes,
//! header packing, and message helpers stay in the runtime.

use std::fmt;
use std::io;

/// 1024-bit frame: 32 slots × 32 bits each. The diagonal (bit `i` of
/// slot `i`, for `i = 0..32`) carries the 32-bit CRC-32C of the rest of
/// the frame (with the diagonal cleared).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Frame32(pub [u32; 32]);

impl Frame32 {
    /// All zeros (including diagonal).
    pub fn new() -> Self { Frame32([0u32; 32]) }

    /// Encode a 31-bit value into slot `slot`, **leaving the diagonal CRC
    /// bit (bit `slot`) untouched**. Call [`Self::update_crc`] before
    /// transmitting.
    pub fn set(&mut self, slot: usize, value: u32) {
        debug_assert!(slot < 32);
        let v = value & 0x7FFF_FFFF;
        let lo_mask = if slot == 0 { 0 } else { (1u32 << slot) - 1 };
        let lo = v & lo_mask;
        let hi = if slot >= 31 { 0 } else { (v >> slot) << (slot + 1) };
        let diagonal_keep = self.0[slot] & (1u32 << slot);
        self.0[slot] = diagonal_keep | lo | hi;
    }

    /// Inverse of [`Self::set`] — recover the 31-bit data value of slot
    /// `slot`, ignoring the diagonal CRC bit.
    pub fn get(&self, slot: usize) -> u32 {
        debug_assert!(slot < 32);
        let s = self.0[slot] & !(1u32 << slot);
        let lo_mask = if slot == 0 { 0 } else { (1u32 << slot) - 1 };
        let lo = s & lo_mask;
        let hi = if slot >= 31 { 0 } else { (s >> (slot + 1)) << slot };
        (lo | hi) & 0x7FFF_FFFF
    }

    /// Compute CRC-32C of the frame with the diagonal cleared, then write
    /// each CRC bit `i` into bit `i` of slot `i`.
    pub fn update_crc(&mut self) {
        for i in 0..32 {
            self.0[i] &= !(1u32 << i);
        }
        let mut buf = [0u8; 128];
        for i in 0..32 {
            buf[i*4..(i+1)*4].copy_from_slice(&self.0[i].to_be_bytes());
        }
        let crc = crc32c::crc32c(&buf);
        for i in 0..32 {
            if (crc >> i) & 1 == 1 {
                self.0[i] |= 1u32 << i;
            }
        }
    }

    /// Recompute the diagonal CRC and compare against the received one.
    pub fn verify_crc(&self) -> bool {
        let mut received: u32 = 0;
        for i in 0..32 {
            if (self.0[i] >> i) & 1 == 1 {
                received |= 1u32 << i;
            }
        }
        let mut buf = [0u8; 128];
        for i in 0..32 {
            let cleared = self.0[i] & !(1u32 << i);
            buf[i*4..(i+1)*4].copy_from_slice(&cleared.to_be_bytes());
        }
        let expected = crc32c::crc32c(&buf);
        received == expected
    }

    /// Serialise to 128 big-endian bytes after refreshing the diagonal CRC.
    pub fn to_bytes(&self) -> [u8; 128] {
        let mut frame = *self;
        frame.update_crc();
        let mut out = [0u8; 128];
        for i in 0..32 {
            out[i*4..(i+1)*4].copy_from_slice(&frame.0[i].to_be_bytes());
        }
        out
    }

    /// Deserialise 128 bytes; returns `Err` on length or CRC mismatch.
    pub fn from_bytes(b: &[u8]) -> Result<Self, FrameError> {
        if b.len() != 128 { return Err(FrameError::WrongLength(b.len())); }
        let mut f = Frame32::new();
        for i in 0..32 {
            f.0[i] = u32::from_be_bytes([b[i*4], b[i*4+1], b[i*4+2], b[i*4+3]]);
        }
        if !f.verify_crc() { return Err(FrameError::CrcMismatch); }
        Ok(f)
    }
}

impl Default for Frame32 {
    fn default() -> Self { Self::new() }
}

#[derive(Debug)]
pub enum FrameError {
    WrongLength(usize),
    CrcMismatch,
    Io(io::Error),
}

impl fmt::Display for FrameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FrameError::WrongLength(n) => write!(f, "frame length {} != 128", n),
            FrameError::CrcMismatch    => write!(f, "frame CRC-32C mismatch"),
            FrameError::Io(e)          => write!(f, "io: {}", e),
        }
    }
}

impl std::error::Error for FrameError {}

impl From<io::Error> for FrameError {
    fn from(e: io::Error) -> Self { FrameError::Io(e) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_default_frame() {
        let f = Frame32::new();
        let bytes = f.to_bytes();
        let g = Frame32::from_bytes(&bytes).expect("verify");
        assert_eq!(g.to_bytes(), bytes);
    }

    #[test]
    fn set_get_round_trip() {
        let mut f = Frame32::new();
        for slot in 0..32 {
            let v = 0x5A5A_5A5A_u32 & 0x7FFF_FFFF;
            f.set(slot, v);
            assert_eq!(f.get(slot), v, "slot {}", slot);
        }
    }

    #[test]
    fn corruption_detected() {
        let mut f = Frame32::new();
        f.set(5, 0xDEAD_BEEF & 0x7FFF_FFFF);
        f.update_crc();
        assert!(f.verify_crc());
        f.0[10] ^= 1u32 << 7;
        assert!(!f.verify_crc(), "bit-flip in non-diagonal must be detected");
    }
}
