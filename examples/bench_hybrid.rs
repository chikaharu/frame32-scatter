//! Throughput micro-benchmark: hardware CRC-32C detection-pass on a
//! HybridFrame4 group vs. a single Frame32.
//!
//! Reports: per-frame detection latency, per-group detection latency,
//! and effective MiB/s. Single-Frame32 path is the baseline; the
//! HybridFrame4 path multiplies per-frame work by 4 and divides
//! payload by 31 information bits per group, so the headline figure
//! is the **ratio of group-throughput to baseline-throughput**.

use frame32_scatter::hybrid_hadamard::HybridFrame4;
use frame32_scatter::Frame32;
use std::hint::black_box;
use std::time::Instant;

const WARMUP_ITERS: u64 = 50_000;
const ITERS: u64 = 500_000;

fn bench<F: FnMut()>(mut body: F, iters: u64) -> std::time::Duration {
    for _ in 0..WARMUP_ITERS { body(); }
    let t0 = Instant::now();
    for _ in 0..iters { body(); }
    t0.elapsed()
}

fn main() {
    let frame = {
        let mut f = Frame32::new();
        f.set(1, 0x1234_5678 & 0x7FFF_FFFF);
        f.update_crc();
        f
    };
    let group = HybridFrame4::encode(0x1234_5678 & 0x7FFF_FFFF);

    let solo = bench(|| {
        let ok = black_box(&frame).verify_crc();
        black_box(ok);
    }, ITERS);

    let hybrid = bench(|| {
        let ok = black_box(&group).verify_all();
        black_box(ok);
    }, ITERS);

    let solo_ns_per   = solo.as_nanos()   as f64 / ITERS as f64;
    let hybrid_ns_per = hybrid.as_nanos() as f64 / ITERS as f64;

    let solo_bytes_per_op   = 128.0;
    let hybrid_bytes_per_op = 512.0;
    let solo_mibs   = solo_bytes_per_op   / solo_ns_per   * 1e9 / (1024.0 * 1024.0);
    let hybrid_mibs = hybrid_bytes_per_op / hybrid_ns_per * 1e9 / (1024.0 * 1024.0);

    println!("path\titers\tns_per_op\twire_bytes_per_op\tMiB_per_s");
    println!("solo_frame32\t{}\t{:.2}\t{}\t{:.1}",
        ITERS, solo_ns_per, solo_bytes_per_op as u32, solo_mibs);
    println!("hybrid_frame4\t{}\t{:.2}\t{}\t{:.1}",
        ITERS, hybrid_ns_per, hybrid_bytes_per_op as u32, hybrid_mibs);

    let info_bits_solo   = 31.0;
    let info_bits_hybrid = 31.0;
    let solo_info_ns_per_bit   = solo_ns_per   / info_bits_solo;
    let hybrid_info_ns_per_bit = hybrid_ns_per / info_bits_hybrid;
    println!("\n# information-bit cost (solo carries 31 info bits per frame, \
              hybrid carries 31 info bits per 4-frame group)");
    println!("solo_frame32 ns/info_bit  : {:.3}", solo_info_ns_per_bit);
    println!("hybrid_frame4 ns/info_bit : {:.3} ({:.2}× solo)",
        hybrid_info_ns_per_bit, hybrid_info_ns_per_bit / solo_info_ns_per_bit);
    let throughput_ratio = hybrid_mibs / solo_mibs;
    println!("hybrid wire-throughput / solo wire-throughput : {:.3}",
        throughput_ratio);
}
