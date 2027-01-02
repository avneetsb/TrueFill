# RFC-0031: Adaptive Zstd Dictionary Training for Intraday Bronze Binary Streams

- **Original ID:** `RFC-C13-01`
- **Status:** Open (design note & graduation path)
- **Component:** [C13 Lakehouse](../spec/components/C13_medallion_data_pipeline.md)
- **Owning Spec Section:** [`RFC-C13-01` — Adaptive Zstd Dictionary Training for Intraday Bronze Binary Streams](../spec/components/C13_medallion_data_pipeline.md#rfc-c13-01--adaptive-zstd-dictionary-training-for-intraday-bronze-binary-streams)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Open Parameters:** Dictionary size (`64 KiB` vs `112 KiB`), retraining cadence (monthly per broker), and minimum file count (`>= 100` sample frames).
- **Experimental Protocol:** Benchmark trained per-broker `zstd 0.13` dictionaries (`3 × 112 KiB`) against standard `ZSTD(level=3)` across 10 full trading days of Dhan, Zerodha, and Fyers raw `.bin.zst` Bronze files.
- **Graduation Criteria:** Achieves `>= 20%` additional Bronze size reduction with `< 10%` CPU increase and clean self-describing dictionary ID headers for long-term decoding.
