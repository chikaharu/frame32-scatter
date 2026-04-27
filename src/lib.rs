//! `frame32-scatter` — research crate for the 1024-bit `Frame32` family of
//! CRC-32C scatter patterns, error injectors, parity-layer alternatives,
//! conditional-entropy sweep, and a small bench harness.
//!
//! Extracted from the `--features experimental` research harness of
//! [chikaharu/tren-crc](https://github.com/chikaharu/tren-crc) (Tasks
//! #23–#26). This crate is intentionally self-contained: it ships its
//! own minimal [`Frame32`] container so it can be consumed as a plain
//! library without pulling in the full `tren` runtime.
//!
//! # Modules
//! - [`scatter`]    — `ScatterPattern` trait + `Diagonal`, `AntiDiagonal`,
//!                    `Permuted`, `Hadamard` (4-replica majority vote)
//! - [`crc_impls`]  — Eight CRC-32C implementations (HW, table, slice-by-8,
//!                    branchless bitwise, popcount-XOR, SIMD SSE2/AVX2)
//! - [`parity_layer`] — Alternative parity layouts (`Crc32Only`,
//!                      `RowXorPlusCrc`, `ColXorPlusCrc`, `SplitOddEven16`)
//! - [`entropy_sweep`] — Plug-in Miller–Madow `H(diag | body_bucket)`
//!                       estimator + per-pattern detection sweep
//! - [`inject`]     — Bit-flip, multi-bit, burst, even-bit error injectors
//! - [`data`]       — Deterministic random `Frame32` generators
//! - [`stats`]      — Wilson detection-rate intervals + entropy helpers
//! - [`bench`]      — Min/median/p99 latency + frames-per-second harness
//! - [`bool_ops`]   — XNOR / NAND / XOR3 helpers used by `crc_impls`
//! - [`hybrid_hadamard`] — `HybridFrame4`: 4-frame group (HW CRC inside,
//!                        Hadamard `[4, 1, 4]` outer) recovering 1..3
//!                        fully-wiped inner frames at full HW speed
//!                        (Task #37)
//!
//! # Research conclusions (Tasks #23–#26)
//! See `docs/diagonal_entropy.md`, `docs/even_bit_detection.md`,
//! `docs/simd_branchless_crc.md` for the full write-ups. Headline
//! findings:
//!
//! - **Scatter pattern is irrelevant to detection power among full-32-bit
//!   CRC layouts** (`Diagonal`, `AntiDiagonal`, `Permuted` all hit 100 %
//!   on six error classes; geometric / hardware reasons keep `Diagonal`
//!   in production).
//! - **Hadamard 4-replica majority vote** is intentionally lossy: 8
//!   information bits, ~81 % detection on `DiagonalOnly(8)`; useful as a
//!   correction-capable layer, not as a 1:1 CRC replacement.
//! - **`crc32c_hw` (~40 ns / frame, 2.58 GiB/s)** dominates every software
//!   alternative; `crc32c_simd_avx2_x4` is *slower* than `_sse2_x4` because
//!   the spec-mandated 4-lane signature wastes AVX2's upper lanes.
//! - **Even-bit re-budgeting via `parity_layer` does not help**: within
//!   the spec range (n ≤ 32 bit flips, burst ≤ 32) all four layouts hit
//!   100 % detection × 10 000 trials.

pub mod frame;
pub use frame::{Frame32, FrameError};

pub mod bench;
pub mod bool_ops;
pub mod crc_impls;
pub mod data;
pub mod entropy_sweep;
pub mod hybrid_hadamard;
pub mod inject;
pub mod parity_layer;
pub mod scatter;
pub mod stats;
