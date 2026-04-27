# HW CRC × Hadamard hybrid frame group (`HybridFrame4`)

> Research write-up for **Task #37** of the
> [chikaharu/tren-crc](https://github.com/chikaharu/tren-crc) project.
> Crate: [`frame32-scatter v0.1.x`](https://github.com/chikaharu/frame32-scatter),
> module [`hybrid_hadamard`](../src/hybrid_hadamard.rs).

## 1. Motivation

Tasks #25 and #26 closed two complementary results:

| | best primitive | strength | weakness |
|---|---|---|---|
| #25 (HW CRC) | `crc32c_hw` | **2.58 GiB/s**, 100 % detection on 6 error classes | detection-only, no correction |
| #26 (Hadamard 4-replica) | `scatter::Hadamard` | corrects 1 bit-flip per 4-replica group | only **8 information bits** per `Frame32`, ~81 % detection on `DiagonalOnly(8)` |

Each primitive in isolation is a one-sided trade-off. The hybrid asks
whether stacking them — **HW CRC inside each frame, Hadamard 4-replica
across four frames** — gives correction-capable frame groups *without*
giving up the HW path's detection power or speed.

## 2. Construction

A `HybridFrame4` is a contiguous group of `4 × Frame32 = 4 × 128 = 512`
wire bytes. Encoding maps a 31-bit information word `m` into all four
inner frames:

| slot | content |
|---|---|
| 0 | replica index `i ∈ {0,1,2,3}` |
| 1 | `m` (31 bits) |
| 2..31 | zero |
| diagonal | refreshed CRC-32C of the rest of the inner frame |

Decoding is **CRC-erasure majority**:

1. Run `verify_crc()` on each inner `Frame32` — yields a `[bool; 4]`
   erasure mask.
2. Read slot 1 of every CRC-passing frame; take the simple majority.
3. If two CRC-passing frames disagree, return
   `HybridDecodeError::SurvivorsDisagree` (only reachable via
   simultaneous CRC-32C false passes — probability per frame is
   ≤ 2⁻³² ≈ 2.3 · 10⁻¹⁰ for random errors).
4. If zero frames pass, return `HybridDecodeError::AllFramesCorrupted`.

This is the binary `[4, 1, 4]` repetition code at the **frame** level,
which is the simplest non-trivial Hadamard simplex code (`H(2)`). The
**inner** code is the existing diagonal CRC-32C `Frame32` from
[`frame.rs`](../src/frame.rs); the **outer** code is the repetition.

### 2.1 Coding-theory bound

Per-frame CRC-32C is treated as a hard erasure indicator
(undetected-corruption probability 2⁻³² per frame ≪ noise floor
of any feasible Monte-Carlo run). Treating per-frame failure as an
erasure, the outer `[4, 1, 4]` code has:

- minimum distance `d = 4`
- **erasure-correction capability** `t_e = d − 1 = 3`
- **error-correction capability** (no erasure markers) `t_c = ⌊(d−1)/2⌋ = 1`

So in the inner-CRC-erasure-decoding model **up to 3 of 4 frames may be
fully wiped** and the group still recovers `m`. Only the simultaneous
loss of all 4 frames is uncorrectable, and even that case is
**detected** (group-level uncorrectable error).

## 3. Detection / correction sweep

`examples/exp_hybrid_hadamard.rs`, 5 000 randomised trials per cell,
6 error classes × `k ∈ {1, 2, 3, 4}` simultaneously corrupted inner
frames. Raw TSV: [`hybrid_hadamard_data.tsv`](./hybrid_hadamard_data.tsv).

| k | error class | trials | detected | corrected | correct rate (Wilson 95 %) |
|---|---|---|---|---|---|
| 1 | SingleBit, DoubleBit, Random8, Random32, Burst16, FullWipe1024 | 5000 each | 5000 | 5000 | **1.0000** [0.9992, 1.0000] |
| 2 | (same six classes) | 5000 each | 5000 | 5000 | **1.0000** [0.9992, 1.0000] |
| 3 | (same six classes) | 5000 each | 5000 | 5000 | **1.0000** [0.9992, 1.0000] |
| 4 | (same six classes) | 5000 each | 5000 | 0    | 0.0000 [0.0000, 0.0008] |

`detected` here means "decoder returned an `Err` *or* returned the
correct `m` via erasure-correction". `corrected` is the strict
"decoder returned the original `m`" count. The k = 4 row is the
expected uncorrectable cell: every trial is **detected** as
`AllFramesCorrupted` but no trial recovers `m` — exactly the
information-theoretic boundary.

There were **zero** `SurvivorsDisagree` events across all 120 000
trials, consistent with the ≤ 2⁻³² CRC-32C false-pass bound.

This **exceeds the task's pre-stated expectation** ("2-frame
simultaneous corruption: detected but uncorrectable"): the experiment
shows **2- and 3-frame full corruption are also fully correctable**,
because the per-frame CRC-32C is a near-perfect erasure indicator and
the rate-1/4 outer code has plenty of margin.

## 4. Throughput cost

`examples/bench_hybrid.rs`, 500 000 verify-pass iterations per path
after a 50 000-iteration warm-up, x86-64 with SSE 4.2 (`crc32c_hw`).
Raw output: [`hybrid_hadamard_bench.txt`](./hybrid_hadamard_bench.txt).

| path | ns / op | wire bytes / op | wire MiB/s | ratio vs solo |
|---|---|---|---|---|
| `Frame32` solo | 35.57 | 128 | **3431.5** | 1.000 |
| `HybridFrame4` (verify-all)  | 153.69 | 512 | **3177.1** | **0.926** |

The HW CRC verify path scales almost linearly with byte count — the
hybrid loses only **7.4 %** of wire throughput, well inside the
task's ≤ 30 % budget.

The information-bit cost is the inverse trade-off: solo carries 31
information bits per 128 wire bytes (≈ 0.242 info-bits / byte), hybrid
carries 31 information bits per 512 wire bytes (≈ 0.061 info-bits /
byte), so the per-information-bit verify cost is **4.32× the solo
path**. The hybrid is intended for low-rate metadata channels where
this rate cost is cheap relative to the value of single-frame-loss
correction (e.g. job-control headers, stream framing checkpoints).

## 5. Conclusion

- **Correction is stronger than the task hypothesised**: 1, 2, *and*
  3 simultaneously corrupted inner frames are recovered with
  probability 1.0 across all six error classes (n = 5 000 each, Wilson
  95 % LB ≥ 0.9992). Only the all-four-corrupted case is
  uncorrectable, and that case is still **detected**.
- **Cost is well inside budget**: 7.4 % wire-throughput drop relative
  to `Frame32` solo; absolute throughput stays at 3.18 GiB/s on the
  same SSE 4.2 hardware path.
- **Recommended adoption envelope**: low-rate metadata channels
  (control plane, framing checkpoints, job descriptors) where the
  4× wire-footprint is acceptable in exchange for single-frame-loss
  correction at full HW CRC speed. Not recommended as a general
  payload replacement (the 4× rate cost dominates).
- **Production guardrail**: keep the experimental gating; before any
  production wiring, re-run §3 on the target hardware to confirm the
  CRC false-pass rate (the analysis assumes 2⁻³², which is the
  Stone-Boggs bound for random errors only).

See also: [`diagonal_entropy.md`](./diagonal_entropy.md) (Task #26
context), [`simd_branchless_crc.md`](./simd_branchless_crc.md)
(Task #25 HW path baseline).
