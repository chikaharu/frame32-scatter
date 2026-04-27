# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- **`hybrid_hadamard` module** (`src/hybrid_hadamard.rs`).
  New `HybridFrame4` type: a 4 × `Frame32` group (= 512 wire bytes)
  carrying one 31-bit information word with per-frame CRC-32C +
  outer `[4, 1, 4]` Hadamard simplex (repetition) code.
  Decoder uses inner-CRC erasure indication, so up to **3 of 4
  inner frames may be fully wiped** and the group still recovers
  the info word.
- `examples/exp_hybrid_hadamard.rs` — 6 error class × 1..4
  simultaneously corrupted frame sweep (5 000 trials per cell,
  Wilson 95 % CIs). Reproduces the headline result: 100 %
  correction up to k = 3, 100 % detection at k = 4.
- `examples/bench_hybrid.rs` — solo `Frame32::verify_crc` vs.
  `HybridFrame4::verify_all` HW-path throughput micro-bench.
- `docs/hybrid_hadamard.md`, `docs/hybrid_hadamard_data.tsv`,
  `docs/hybrid_hadamard_bench.txt` — full write-up + raw runs.



## [0.1.0] — 2026-04-27

### Added

Initial extraction from the `--features experimental` research harness of
[chikaharu/tren-crc](https://github.com/chikaharu/tren-crc) (Tasks #23–#26).

- **`Frame32`** — minimal 1024-bit container (`pub struct Frame32(pub [u32; 32])`)
  with diagonal CRC-32C operations (`update_crc`, `verify_crc`, `to_bytes`,
  `from_bytes`). Self-contained subset of the `tren-crc` runtime container.
- **`scatter`** — `ScatterPattern` trait + `Diagonal`, `AntiDiagonal`,
  `Permuted`, `Hadamard` implementations. The Hadamard layout is a 4-replica
  majority-vote variant with intentionally lossy 8-bit information capacity.
- **`crc_impls`** — Eight CRC-32C implementations bit-exact verified against
  the production reference: `crc32c_hw`, `crc32c_table`, `crc32c_slice_by_8`,
  `crc32c_branchless_bitwise`, `crc32c_branchless_bitwise_v2`,
  `crc32c_popcount_xor`, `crc32c_simd_sse2_x4`, `crc32c_simd_avx2_x4`.
- **`parity_layer`** — `ParityLayout` enum with four variants: `Crc32Only`,
  `RowXorPlusCrc { k }`, `ColXorPlusCrc { k }`, `SplitOddEven16`.
- **`entropy_sweep`** — Plug-in Miller–Madow conditional-entropy estimator
  `H(diag | body_bucket)` at bucket widths 8/16/32 bits + per-pattern
  detection-rate sweep against six error classes.
- **`inject`** — Bit-flip, multi-bit, burst, and even-bit error injectors.
- **`data`** — Deterministic random `Frame32` generators.
- **`stats`** — Wilson detection-rate intervals and entropy helpers.
- **`bench`** — Min/median/p99 latency + frames-per-second measurement
  harness.
- **`bool_ops`** — XNOR / NAND / XOR3 helpers used by branchless `crc_impls`.
- **Examples** — `exp_diagonal_entropy`, `exp_even_bit`, `bench_crc_impls`.
- **Docs** — `docs/diagonal_entropy.md`, `docs/even_bit_detection.md`,
  `docs/simd_branchless_crc.md` (full theoretical analyses) plus raw output
  TSV/text fixtures.
- CI: `cargo build --all-targets`, `cargo test`, plus example builds and
  optional `fmt`/`clippy` checks.

### Research conclusions (carried over from `tren-crc`)

- Among full-32-bit-CRC scatter patterns (`Diagonal`, `AntiDiagonal`,
  `Permuted`), all detect 100 % across all six error classes — **scatter
  pattern is irrelevant to detection power**. `Diagonal` stays in
  production for geometric (transpose-invariant) and HW-accelerated CRC
  reasons.
- `crc32c_hw` (~40 ns / frame, 2.58 GiB/s) dominates every software
  alternative; the spec-mandated 4-lane SIMD signature is what makes
  `crc32c_simd_avx2_x4` *slower* than `_sse2_x4`.
- `parity_layer` re-budgeting yields no observable detection improvement
  in the spec range (n ≤ 32 bit flips, burst ≤ 32). The Hadamard layout
  trades information density for correction capability.

[Unreleased]: https://github.com/chikaharu/frame32-scatter/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/chikaharu/frame32-scatter/releases/tag/v0.1.0
