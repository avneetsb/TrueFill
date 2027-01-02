# ADR-0064: `f32` Metal GPU Screening Paired with Mandatory `i64`/`f64` CPU Final Verification

- **Original ID:** `ADR-C15-02`
- **Status:** Proposed
- **Component:** [C15 Compute](../spec/components/C15_apple_silicon_compute_engine.md)
- **Owning Spec Section:** [`ADR-C15-02` — `f32` Metal GPU Screening Paired with Mandatory `i64`/`f64` CPU Final Verification](../spec/components/C15_apple_silicon_compute_engine.md#adr-c15-02--f32-metal-gpu-screening-paired-with-mandatory-i64f64-cpu-final-verification)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Status:** Accepted (v1)
- **Context:** Apple Metal GPUs execute `f32` arithmetic at massive throughput (`10–30+ TFLOPS` on Pro/Max/Ultra) but do not offer native hardware `f64` compute pipelines. Conversely, Indian rupee accounting, L5 fills, and statistical edge verification demand exact `i64` / `f64` math.
- **Decision:** Restrict Metal `f32` kernels strictly to high-volume screening, batched Black-76 surfaces, Monte Carlo bootstraps, and ML/RL tensors; mandate that every candidate advancing into C04's final gauntlet or C09 execution is verified strictly in exact `i64` / `f64` CPU arithmetic.
- **Alternatives Considered:** (1) Software double-single (`f32+f32`) emulation on Metal (rejected: 6×–10× slower and fragile across Metal shader optimizer versions). (2) Trusting `f32` PnL directly (rejected: unacceptable rounding error on INR financial accounting).
- **Consequences:** Blazing research speed AND exact 0-paise financial integrity.
