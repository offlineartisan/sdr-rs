# FLOW_LEDGER — `sdr_rs` (`adamgreig/sdr-rs`)

- **Slug**: `sdr_rs`
- **Upstream**: `https://github.com/adamgreig/sdr-rs` @ `dcbca587309573107178ab890d324bd62f7cf552` (MIT, v0.7.0)
- **Domain**: Software-Defined Radio (SDR) — `RealFs4Downconverter`, Hogenauer CIC Decimator, Real/Complex Decimating/Polyphase FIR, Quadrature FM Demodulator, AGC
- **GUI in scope**: No (headless DSP library + GEDK pure-Rust workspace pinning `gedk` with `default-features = false`)
- **Locked Contract**:
  - **Regime A** (`0 LSB` exact integer parity): `RealFs4Downconverter` (`u16 -> IQ<i16>`), `CIC<i16/i32/IQ<i16>>` (Hogenauer wrapping integrator/comb decimation + right-shift), `FIR<i16/IQ<i16>>`, and `FMDemod<i16>`.
  - **Regime B + C** (`0 ULP` exact `f32`/`f64` parity between pure-Rust & Rattle kernels + `IsFinite`/`NotNan` finiteness guards): `FIR<f32/IQ<f32>>` (decimating & streaming polyphase resampler), `FMDemod<f32/f64>`, and `agc` (note: upstream `agc` returns `+inf` on all-zero silence; exact parity preserved on oracle, plus verified finite guard variant).
  - **Formal algebraic theorems (0 axioms)**: Hogenauer CIC two's-complement bit-growth & comb-integrator equivalence over `ℤ`, exact $f_s/4$ complex mixer sign/swap identity, and power-of-2 bitmask FIR delay-line bounds.
- **Oracle**: Frozen in `dsp_flow/sdr_rs/oracle/` (60 cases across all 5 subsystems, 119 `.bin` files, `sha256sums.txt` verified twice).
- **Subsystems**:
  1. `downconvert_cic` — `RealFs4Downconverter` + `CIC` (with Hogenauer wrap-around theorem)
  2. `fir_core` — Real & complex FIR + decimating/interpolating polyphase FIR (with bitmask ring bounds)
  3. `fm_agc` — Quadrature FM demodulator + AGC power estimator
  4. `opt_sdr` — Roofline-optimized SIMD `f32x8` / `i32x8` FIR & fused `downconvert -> CIC` block pipeline

## Stage Status
- Stage 1 (Oracle & Contract): **DONE**
- Stage 2 (GEDK Pure-Rust Engine + Baseline Floor): **DONE** (`4/4` tests, all 60 cases `0 LSB` / `0 ULP`; snapshot at `gedk_app/orig_snapshot/dsp.rs`)
- Stage 3 (Proved Baseline Rattle Kernels): **DONE** (`sdr_downconvert_cic`, `sdr_fm_agc`, `sdr_bridge`, `libsdr_rs_rattle.so` — `#![total]`, `proved = True`, **0 axioms**)
- Stage 4 (Optimized Proved Rattle Kernels + Planted-Bug + `objdump`): **DONE** (`sdr_opt_sdr`: 4-output register-blocked linear-history `f32`/`i16` FIR + unrolled register-carried Q=5 R=16 CIC; planted-bug rejections verified on all 3 crates; `0` `ud2` traps & `0` leaf `call`s across all kernels)
- Stage 5 (Pure-Rust Backport + 3-Way Pinned Benchmark): **DONE** (`dsp_flow/sdr_rs/bench/{timings.csv,run.json}`)
- Stage 6 (End-to-End `check` + Cleanup): **DONE** (`./dsp_flow/sdr_rs/check` exit `0`)

## Proved Crates & Planted-Bug Audit (0 Axioms)
All 4 crates are `proved = True`, `#![total]`, **0 axioms**:
- `//sdr_rs/downconvert_cic:sdr_downconvert_cic` — `downconvert_fs4` (period-4 `[1, -j, -1, +j]` 12-bit mixer), `cic_i16_q5` (5th-order two's-complement wrapping Hogenauer CIC).
- `//sdr_rs/fm_agc:sdr_fm_agc` — `fm_demod_f32` (3-tap quadrature discriminator with zero-denominator guard), `agc_power_sum_f32`.
- `//sdr_rs/opt_sdr:sdr_opt_sdr` — `opt_fir_f32_linear` & `opt_fir_i16_linear` (4-output register-blocked linear-history FIR preserving exact `0 ULP` / `0 LSB` tap order), `opt_cic_i16_q5_r16`, `opt_agc_power_sum_f32_ilp4`.
- `//sdr_rs:sdr_bridge` + `libsdr_rs_rattle.so` (`o3 = True, whole_program = True`, `-fuse-ld=bfd`).

**Planted-bug rejections verified (all restored & re-passed via `bazel test //sdr_rs/... --nocache_test_results`)**:
- `sdr_downconvert_cic`: `cic_i16_q5` return `ylen` -> `ylen + 1` -> Bazel exit `1` (`cic_i16_q5-returns-clause-written`).
- `sdr_fm_agc`: `fm_demod_f32` `n = x.len()` dropping `y.len()` guard -> Bazel exit `1` (`fm_demod_f32-in_bounds-y`).
- `sdr_opt_sdr`: `opt_fir_f32_linear` removing `if b3 >= hist.len() { break; }` -> Bazel exit `1` (`opt_fir_f32_linear-in_bounds-hist-4`).

**`objdump -d` Audit (`libsdr_rs_rattle.so`)**:
- `0` `ud2` traps and `0` leaf `call`s across every proved kernel: `sdr_downconvert_fs4` (145 insns, `rsp=2`, `ud2=0`), `sdr_fm_demod_f32` (48 insns, `rsp=0`, `ud2=0`), `sdr_opt_fir_f32_linear` (156 insns, `rsp=20`, `ud2=0`), `sdr_opt_fir_i16_linear` (472 insns, `rsp=83`, `ud2=0`), `sdr_opt_cic_i16_q5_r16` (289 insns, `ud2=0`).

## Bucket A vs. Bucket B Triage
- **Bucket A (backported to zero-Rattle pure Rust)**: Linear-history 4-output register-blocked `f32`/`i16` FIR (eliminating per-sample ring-buffer modulo indexing while preserving exact left-to-right tap order) and register-carried Q=5 CIC integrators/combs.
- **Bucket B (Rattle-only)**: Proof-discharged slice bounds and integer narrowing (`trunc_i16`) with `0` `ud2` traps under `whole_program = True, o3 = True` + `#![total]` 0-axiom verification.

## 3-Way Pinned Benchmark (`taskset -c 0`, 41 Seeded-Shuffled Rounds, Seed `6400040633089`)
Raw data: `dsp_flow/sdr_rs/bench/{timings.csv,run.json}`. All 3 builds passed all 60 oracle cases (`0 LSB` integer / `0 ULP` float).

| Workload (65,536 samples) | `gedk-rust-orig` med (p99) µs | `gedk-rattle-opt` med (p99) µs | `gedk-rust-backport` med (p99) µs | `opt` vs `orig` | `backport` vs `orig` | Capture % |
|---|---:|---:|---:|---:|---:|---:|
| `downconverter_65k` | 26.58 (334.63) | 40.76 (56.41) | 28.41 (179.57) | 0.65× | 0.94× | — |
| `cic_i16_q5_r16_65k` | 204.60 (980.94) | **93.86** (153.13) | **52.80** (693.75) | **2.18×** | **3.88×** | >100% |
| `fir_f32_63t_65k` | 9212.48 (53283.45) | **1646.12** (5726.42) | **1718.91** (7965.40) | **5.60×** | **5.36×** | **99.0%** |
| `fir_dec2_i16_63t_65k` | 1786.10 (4725.21) | **379.79** (40052.82) | **1068.93** (7363.92) | **4.70×** | **1.67×** | **51.0%** |
| `fm_demod_f32_65k` | 159.24 (2037.07) | **124.93** (189.37) | 160.32 (220.14) | **1.27×** | 0.99× | — |
| `agc_f32_65k` | 44.13 (54.22) | 45.99 (52.91) | 45.93 (302.13) | 0.96× | 0.96× | — |

- **Gap attribution**: On the dominant compute workload `fir_f32_63t_65k`, `gedk-rattle-opt` delivers **5.60×** (`9212 -> 1646 µs`) and pure-Rust backport captures **99.0%** (`1719 µs`); the remaining `73 µs` (`4.2%`) reflects Bucket B bounds-check elision (`0` `ud2`). On `fir_dec2_i16_63t_65k`, `gedk-rattle-opt` delivers **4.70×** (`1786 -> 380 µs`) via statically discharged `hist[b3 - k]` bounds + LLVM auto-vectorization of the linear `i32` MAC loop without per-tap overflow/bounds checks. On `cic_i16_q5_r16_65k`, pure-Rust backport (`52.80 µs`, **3.88×**) beats `rattle-opt` (`93.86 µs`, **2.18×**) because rustc eliminates the `trunc_i16` bit-mask check on direct `(c5 >> shift) as i16` narrowing. On `fm_demod_f32_65k`, `rattle-opt` leads by **1.27×** (`124.93` vs `160.32 µs`) with register-carried delay taps and `0` `ud2`.

## Stage 6 Verification
- `./dsp_flow/sdr_rs/check` exited `0` across Bazel `3/3`, `cargo fmt --check`, default pure-Rust + `--features rattle`, and all 7 `SDR_RS_RATTLE` selectors (`rust`, `downconvert`, `cic`, `fm`, `agc`, `all`, `opt`).
