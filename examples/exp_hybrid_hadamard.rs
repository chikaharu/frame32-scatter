//! Hybrid HW-CRC × Hadamard 4-replica detection / correction sweep.
//!
//! Sweeps `k = 1..=4` simultaneously corrupted inner frames across six
//! error classes from [`frame32_scatter::inject`]. For each `(k, class)`
//! cell we run `TRIALS = 5_000` randomised trials and report:
//!
//! - detection rate (any inner CRC fails OR decoder rejects)
//! - correction rate (decoder returns the original info word)
//! - 95 % Wilson interval on the correction rate
//!
//! Output is a TSV ready to copy into `docs/hybrid_hadamard.md`.

use frame32_scatter::hybrid_hadamard::{HybridDecodeError, HybridFrame4};
use frame32_scatter::inject::{flip_burst, flip_random_n};
use frame32_scatter::stats::detection_rate;
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

const TRIALS: u32 = 5_000;
const INFO: u32 = 0x1234_5678 & 0x7FFF_FFFF;

#[derive(Copy, Clone)]
enum ErrClass {
    SingleBit,
    DoubleBit,
    Random8,
    Random32,
    Burst16,
    FullWipe,
}

impl ErrClass {
    fn name(self) -> &'static str {
        match self {
            ErrClass::SingleBit => "SingleBit",
            ErrClass::DoubleBit => "DoubleBit",
            ErrClass::Random8   => "Random8",
            ErrClass::Random32  => "Random32",
            ErrClass::Burst16   => "Burst16",
            ErrClass::FullWipe  => "FullWipe1024",
        }
    }
}

fn corrupt(frame: &mut frame32_scatter::Frame32, class: ErrClass, rng: &mut StdRng) {
    match class {
        ErrClass::SingleBit => { let _ = flip_random_n(frame, 1, rng); }
        ErrClass::DoubleBit => { let _ = flip_random_n(frame, 2, rng); }
        ErrClass::Random8   => { let _ = flip_random_n(frame, 8, rng); }
        ErrClass::Random32  => { let _ = flip_random_n(frame, 32, rng); }
        ErrClass::Burst16   => {
            let start = rng.gen_range(0..(1024 - 16));
            flip_burst(frame, start, 16);
        }
        ErrClass::FullWipe  => flip_burst(frame, 0, 1024),
    }
}

fn pick_k_distinct(rng: &mut StdRng, k: usize) -> Vec<usize> {
    use std::collections::HashSet;
    let mut s: HashSet<usize> = HashSet::new();
    while s.len() < k {
        s.insert(rng.gen_range(0..4));
    }
    s.into_iter().collect()
}

fn sweep_cell(k: usize, class: ErrClass, seed: u64) -> (u64, u64, u64, u64) {
    let mut rng = StdRng::seed_from_u64(seed);
    let mut detected = 0u64;
    let mut corrected = 0u64;
    let mut survivors_disagree = 0u64;
    for _ in 0..TRIALS {
        let mut group = HybridFrame4::encode(INFO);
        let victims = pick_k_distinct(&mut rng, k);
        for v in &victims {
            corrupt(&mut group.frames[*v], class, &mut rng);
        }
        match group.decode() {
            Ok(report) => {
                if report.info == INFO {
                    corrected += 1;
                    if report.corrected { detected += 1; }
                } else {
                    detected += 1;
                }
            }
            Err(HybridDecodeError::AllFramesCorrupted) => detected += 1,
            Err(HybridDecodeError::SurvivorsDisagree { .. }) => {
                detected += 1;
                survivors_disagree += 1;
            }
            Err(HybridDecodeError::WrongLength(_)) => unreachable!(),
        }
    }
    (TRIALS as u64, detected, corrected, survivors_disagree)
}

fn main() {
    let classes = [
        ErrClass::SingleBit, ErrClass::DoubleBit, ErrClass::Random8,
        ErrClass::Random32,  ErrClass::Burst16,   ErrClass::FullWipe,
    ];
    println!(
        "k_corrupted_frames\terror_class\ttrials\tdetected\tcorrected\
         \tcorrect_rate\twilson_lo\twilson_hi\tsurvivors_disagree"
    );
    let mut seed = 0x4242_BABE_DEAD_F00Du64;
    for k in 1..=4usize {
        for cls in classes {
            let (n, det, corr, dis) = sweep_cell(k, cls, seed);
            seed = seed.wrapping_add(0xA5A5_5A5A_C0DE_C0DE);
            let (rate, lo, hi) = detection_rate(corr, n);
            println!(
                "{}\t{}\t{}\t{}\t{}\t{:.6}\t{:.6}\t{:.6}\t{}",
                k, cls.name(), n, det, corr, rate, lo, hi, dis
            );
        }
    }
}
