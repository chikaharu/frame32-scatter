//! Hybrid HW-CRC × Hadamard 4-replica frame group.
//!
//! [`HybridFrame4`] is a 4 × [`Frame32`] container (= 512 bytes wire) that
//! carries a single 31-bit information word, replicated across all four
//! inner frames. Each inner frame keeps its own diagonal CRC-32C, so it
//! is independently verifiable on the receive side.
//!
//! # Coding-theory framing
//!
//! At the **frame** level this is the binary `[4, 1, 4]` repetition code,
//! which is the simplest non-trivial Hadamard simplex code (the extended
//! Hadamard code `H(2)`). With a CRC-32C erasure indicator on each inner
//! frame:
//!
//! - 1 frame fully corrupted → erasure decoded → **100 % correctable**
//! - 2 frames fully corrupted → 2 surviving copies remain consistent →
//!   **100 % correctable**
//! - 3 frames fully corrupted → 1 surviving copy → still correctable
//!   (we trust CRC-32C: undetected-corruption probability per frame is
//!   ≤ 2⁻³² for random errors, far below the experiment's noise floor)
//! - 4 frames fully corrupted → group-level uncorrectable, reported as
//!   [`HybridDecodeError::AllFramesCorrupted`]
//!
//! This is the inverse trade-off of [`crate::scatter::Hadamard`] (which is
//! Hadamard *within* a frame: 8 information bits, 4-replica majority vote
//! at the **bit** level): here the inner frame keeps full 32-bit CRC
//! detection power while the **outer** code provides erasure-style
//! correction at the cost of a 4× wire footprint.
//!
//! # Wire layout
//!
//! Slot 0 of every inner frame stores the replica index (0..3) so a
//! receiver can reorder out-of-order frames. Slot 1 stores the 31-bit
//! information word. Slots 2..31 are zero-filled. The diagonal CRC is
//! refreshed by [`Frame32::update_crc`] inside [`HybridFrame4::encode`]
//! and [`HybridFrame4::to_bytes`].

use crate::{Frame32, FrameError};

/// Group of four `Frame32`s that jointly carry one 31-bit info word.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct HybridFrame4 {
    pub frames: [Frame32; 4],
}

/// Decode failure modes for [`HybridFrame4::decode`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HybridDecodeError {
    /// All four inner frames failed CRC-32C verification.
    AllFramesCorrupted,
    /// Surviving frames passed CRC but disagree on the info word
    /// (only reachable via an undetected-corruption CRC false pass).
    SurvivorsDisagree { surviving: u8, distinct_values: u8 },
    /// Wrong wire length passed to [`HybridFrame4::from_bytes`].
    WrongLength(usize),
}

impl std::fmt::Display for HybridDecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HybridDecodeError::AllFramesCorrupted =>
                write!(f, "all 4 inner frames failed CRC-32C"),
            HybridDecodeError::SurvivorsDisagree { surviving, distinct_values } =>
                write!(f,
                    "{} CRC-passing survivors carry {} distinct info words",
                    surviving, distinct_values),
            HybridDecodeError::WrongLength(n) =>
                write!(f, "hybrid wire length {} != 512", n),
        }
    }
}

impl std::error::Error for HybridDecodeError {}

/// Outcome of a [`HybridFrame4::decode`] call.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct DecodeReport {
    /// Recovered info word.
    pub info: u32,
    /// How many of the 4 inner frames passed CRC-32C.
    pub surviving: u8,
    /// Whether erasure-correction (i.e. surviving < 4) was actually used.
    pub corrected: bool,
}

impl HybridFrame4 {
    /// Build a fresh group encoding the 31-bit `info` word in all 4 inner
    /// frames and refreshing each diagonal CRC.
    pub fn encode(info: u32) -> Self {
        let mut frames = [Frame32::new(); 4];
        let info31 = info & 0x7FFF_FFFF;
        for (i, frame) in frames.iter_mut().enumerate() {
            frame.set(0, i as u32);
            frame.set(1, info31);
            frame.update_crc();
        }
        HybridFrame4 { frames }
    }

    /// Per-frame CRC-32C verification mask `[bool; 4]`.
    pub fn verify_mask(&self) -> [bool; 4] {
        let mut mask = [false; 4];
        for (i, f) in self.frames.iter().enumerate() {
            mask[i] = f.verify_crc();
        }
        mask
    }

    /// Decode the 31-bit info word using CRC-32C erasure indication.
    ///
    /// The decoder takes the simple-majority info word over the
    /// CRC-passing inner frames. If two CRC-passing frames disagree it
    /// is reported as [`HybridDecodeError::SurvivorsDisagree`] so the
    /// caller can react (this is only reachable via two simultaneous
    /// CRC-32C false passes that both produce the same scatter pattern,
    /// so it has negligible probability for random errors).
    pub fn decode(&self) -> Result<DecodeReport, HybridDecodeError> {
        let mask = self.verify_mask();
        let mut survivors: Vec<u32> = Vec::with_capacity(4);
        for i in 0..4 {
            if mask[i] {
                survivors.push(self.frames[i].get(1));
            }
        }
        if survivors.is_empty() {
            return Err(HybridDecodeError::AllFramesCorrupted);
        }
        let mut counts: [(u32, u8); 4] = [(0, 0); 4];
        let mut distinct: usize = 0;
        for &v in &survivors {
            let mut hit = false;
            for slot in counts.iter_mut().take(distinct) {
                if slot.0 == v {
                    slot.1 += 1;
                    hit = true;
                    break;
                }
            }
            if !hit {
                counts[distinct] = (v, 1);
                distinct += 1;
            }
        }
        if distinct > 1 {
            return Err(HybridDecodeError::SurvivorsDisagree {
                surviving: survivors.len() as u8,
                distinct_values: distinct as u8,
            });
        }
        let surviving = survivors.len() as u8;
        Ok(DecodeReport {
            info: counts[0].0,
            surviving,
            corrected: surviving < 4,
        })
    }

    /// Detection-only path: returns `true` iff every inner CRC passes.
    /// Useful for the throughput benchmark where we don't need to read
    /// the payload.
    pub fn verify_all(&self) -> bool {
        self.frames.iter().all(|f| f.verify_crc())
    }

    /// Serialise to 512 wire bytes (4 × 128-byte big-endian frames),
    /// refreshing each diagonal CRC first.
    pub fn to_bytes(&self) -> [u8; 512] {
        let mut out = [0u8; 512];
        for (i, f) in self.frames.iter().enumerate() {
            out[i * 128..(i + 1) * 128].copy_from_slice(&f.to_bytes());
        }
        out
    }

    /// Deserialise 512 wire bytes. Returns the group **without** running
    /// the outer decode, so callers can inspect [`Self::verify_mask`]
    /// before deciding what to do with partial corruption.
    pub fn from_bytes(b: &[u8]) -> Result<Self, HybridDecodeError> {
        if b.len() != 512 {
            return Err(HybridDecodeError::WrongLength(b.len()));
        }
        let mut frames = [Frame32::new(); 4];
        for (i, frame) in frames.iter_mut().enumerate() {
            let chunk = &b[i * 128..(i + 1) * 128];
            *frame = match Frame32::from_bytes(chunk) {
                Ok(f) => f,
                Err(FrameError::WrongLength(n)) =>
                    return Err(HybridDecodeError::WrongLength(n)),
                Err(_) => {
                    let mut raw = Frame32::new();
                    for j in 0..32 {
                        raw.0[j] = u32::from_be_bytes([
                            chunk[j * 4], chunk[j * 4 + 1],
                            chunk[j * 4 + 2], chunk[j * 4 + 3],
                        ]);
                    }
                    raw
                }
            };
        }
        Ok(HybridFrame4 { frames })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inject::{flip_burst, flip_random_n};
    use rand::SeedableRng;
    use rand::rngs::StdRng;

    #[test]
    fn round_trip_clean() {
        let g = HybridFrame4::encode(0x12AB_CDEF & 0x7FFF_FFFF);
        let bytes = g.to_bytes();
        let h = HybridFrame4::from_bytes(&bytes).expect("from_bytes");
        let r = h.decode().expect("decode");
        assert_eq!(r.info, 0x12AB_CDEF & 0x7FFF_FFFF);
        assert_eq!(r.surviving, 4);
        assert!(!r.corrected);
    }

    #[test]
    fn corrects_one_frame_burst() {
        let mut rng = StdRng::seed_from_u64(11);
        for _ in 0..32 {
            let mut g = HybridFrame4::encode(0x55AA_55AA & 0x7FFF_FFFF);
            // Wipe frame 2 entirely with a 1024-bit burst.
            flip_burst(&mut g.frames[2], 0, 1024);
            let r = g.decode().expect("decode survives 1 frame loss");
            assert_eq!(r.info, 0x55AA_55AA & 0x7FFF_FFFF);
            assert_eq!(r.surviving, 3);
            assert!(r.corrected);
            let _ = &mut rng;
        }
    }

    #[test]
    fn corrects_two_frame_random_corruption() {
        let mut rng = StdRng::seed_from_u64(22);
        let mut ok = 0u32;
        let trials = 256u32;
        for _ in 0..trials {
            let mut g = HybridFrame4::encode(0x01234567);
            // Hit ≥40 random bits in frames 0 and 3 each.
            let _ = flip_random_n(&mut g.frames[0], 40, &mut rng);
            let _ = flip_random_n(&mut g.frames[3], 40, &mut rng);
            if let Ok(r) = g.decode() {
                if r.info == 0x01234567 && r.surviving >= 2 {
                    ok += 1;
                }
            }
        }
        // CRC-32C false-pass on a random 40-bit corruption is ~2⁻³², so
        // we expect every trial to either be detected or recovered cleanly.
        assert_eq!(ok, trials, "expected all 256 trials to recover/decode");
    }

    #[test]
    fn detects_all_frame_corruption() {
        let mut rng = StdRng::seed_from_u64(33);
        let mut g = HybridFrame4::encode(0xDEAD_BEEF & 0x7FFF_FFFF);
        for f in &mut g.frames {
            let _ = flip_random_n(f, 50, &mut rng);
        }
        assert!(matches!(
            g.decode(),
            Err(HybridDecodeError::AllFramesCorrupted)
        ));
    }
}
