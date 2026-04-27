# frame32-scatter

Research crate for the 1024-bit `Frame32` family of CRC-32C scatter
patterns, error injectors, parity-layer alternatives, conditional-entropy
sweep, and a small bench harness.

Extracted from the `--features experimental` research harness of
[chikaharu/tren-crc](https://github.com/chikaharu/tren-crc) (Tasks
#23–#26). Self-contained: ships its own minimal `Frame32` container so
it can be consumed without the full `tren` runtime.

## Status

`v0.1.0` — research-grade. Public API is small and stable for the four
primitives below; the `bench` and `entropy_sweep` modules are likely to
grow.

## Modules

| Module | Purpose |
| ------ | ------- |
| [`scatter`]      | `ScatterPattern` trait + `Diagonal`, `AntiDiagonal`, `Permuted`, `Hadamard` (4-replica majority vote) |
| [`crc_impls`]    | Eight CRC-32C implementations (HW, table, slice-by-8, branchless bitwise, popcount-XOR, SIMD SSE2/AVX2) |
| [`parity_layer`] | `ParityLayout`: `Crc32Only`, `RowXorPlusCrc { k }`, `ColXorPlusCrc { k }`, `SplitOddEven16` |
| [`entropy_sweep`]| Plug-in Miller–Madow `H(diag \| body_bucket)` + per-pattern detection sweep |
| [`inject`]       | Bit-flip, multi-bit, burst, even-bit error injectors |
| [`data`]         | Deterministic random `Frame32` generators |
| [`stats`]        | Wilson detection-rate intervals + entropy helpers |
| [`bench`]        | Min / median / p99 latency + frames-per-second harness |
| [`bool_ops`]     | XNOR / NAND / XOR3 helpers used by `crc_impls` |

## Quick start

```toml
[dev-dependencies]
frame32-scatter = "0.1"
```

```rust
use frame32_scatter::{Frame32, scatter::{Diagonal, ScatterPattern, update_with, verify_with}};

let mut frame = Frame32::new();
frame.set(1, 0xDEAD_BEEF & 0x7FFF_FFFF);
update_with(&Diagonal, &mut frame);
assert!(verify_with(&Diagonal, &frame));
```

Examples (`cargo run --release --example <name>`):

- `exp_diagonal_entropy` — entropy + detection sweep across the four scatter patterns.
- `exp_even_bit` — parity-layer detection comparison over six error classes.
- `bench_crc_impls` — min/median/p99 latency for all eight CRC-32C implementations.

## Headline research findings

(Full write-ups in `docs/*.md`.)

| Question | Result |
| --- | --- |
| Does scatter pattern affect detection power among full-32-bit CRC layouts? | **No.** `Diagonal`, `AntiDiagonal`, `Permuted` all hit 100 % on six error classes × 10 000 trials, with identical `H(diag) ≈ 17.33 bits` (saturated). `Diagonal` stays in production for geometric and HW reasons. |
| Is `Hadamard` a viable lossless replacement? | **No** — it intentionally trades information bits for correction capability (8 info bits, ~81 % detection on `DiagonalOnly(8)`, matching the multivariate-hypergeometric prediction of 81.28 %). Useful as a *correction-capable layer*, not a 1:1 CRC replacement. |
| Can software CRC-32C beat `crc32c_hw`? | **No.** `crc32c_hw` ~40 ns / frame, 2.58 GiB/s; closest software alt (`crc32c_slice_by_8`) is 2.3× slower; branchless / SIMD variants are 14–15× slower. `crc32c_simd_avx2_x4` is *slower* than `_sse2_x4` because the spec-mandated 4-lane signature wastes AVX2's upper lanes. |
| Does even-bit re-budgeting via `parity_layer` improve detection? | **No, in the spec range.** All four layouts hit 100 % across n ≤ 32 bit flips and burst ≤ 32. |

## Related

- [chikaharu/tren-crc](https://github.com/chikaharu/tren-crc) — the
  CRC-32C fork of `tren` that originated this research.
- [chikaharu/tren](https://github.com/chikaharu/tren) — upstream `tren`
  (XOR variant).

## License

Apache-2.0. See [`LICENSE-APACHE`](LICENSE-APACHE).

[`scatter`]:        src/scatter.rs
[`crc_impls`]:      src/crc_impls.rs
[`parity_layer`]:   src/parity_layer.rs
[`entropy_sweep`]:  src/entropy_sweep.rs
[`inject`]:         src/inject.rs
[`data`]:           src/data.rs
[`stats`]:          src/stats.rs
[`bench`]:          src/bench.rs
[`bool_ops`]:       src/bool_ops.rs
