# ADR-0056: Lossless CompactL5Codec v2 + Zero Materialized Synthetic L5 On Disk + Pluggable Zero-Lock-In Tiered Vault

- **Original ID:** `ADR-C13-04`
- **Status:** Proposed
- **Component:** [C13 Lakehouse](../spec/components/C13_medallion_data_pipeline.md)
- **Owning Spec Section:** [`ADR-C13-04` — Lossless `CompactL5Codec` v2 + Zero Materialized Synthetic L5 On Disk + Pluggable Zero-Lock-In Tiered Vault *(Storage budget superseded by `ADR-C13-05`)*](../spec/components/C13_medallion_data_pipeline.md#adr-c13-04--lossless-compactl5codec-v2--zero-materialized-synthetic-l5-on-disk--pluggable-zero-lock-in-tiered-vault-storage-budget-superseded-by-adr-c13-05)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** Naive `256 B` Parquet storage (`~1.92 GB/day`, `~475 GB/yr` Silver) plus `365d` local Bronze mandates a `4 TB NVMe` SSD, whereas TrueFill runs on **one machine at a time** (M2 Air, M4 Pro, M5 Max, or any future unknown Linux/macOS cloud VM) with `256 GB`–`512 GB+` free SSD and demands zero vendor lock-in to any single cloud provider.
- **Decision:** (1) Encode Silver L5 via lossless **`CompactL5Codec` (`ticks_l5_compact_v2`)** (tick-quantized deltas + spread ladders + lot-multiples + `FLAG_SUBTICK_EXACT = 0x0020` escape, `~5.8 B/row`, **`~44×`** under `ZSTD(9)` hot / `ZSTD(15)` cold) across [C22](../spec/components/C22_autonomous_instrument_screener.md)'s ultra-lean 3-tiered universe (**`~75–110 MB/day` = `~20–28 GB/yr` Silver, nominal `~24 GB/yr` + `~8 GB/yr` Gold = `~32 GB/yr` total**); (2) **never materialize `FULL_SYNTH` / `BACKFILL_SYNTH` L5 ticks on disk** — store only 1m anchors + `synth_gap_descriptors` and reconstruct on-the-fly in memory/Metal via `ChaCha8Rng` + Black-76 + SVI; (3) adopt **`3 × 112 KiB` `zstd 0.13` dictionaries** (`Dhan`, `Zerodha`, `Fyers`) with `host_probe`-scaled `7d`/`14d`/`30d` local Bronze retention and `90d`/`180d` PG cold Parquet offload (`C21` tax online `< 50 MB/yr`); and (4) abstract offsite/portable remotes behind **`StorageRemoteProfile`** (`usb_vault_crypt` `/Volumes/TrueFillVault` + optional `gdrive_ultra_crypt` with 1-command `tf-cli archive migrate-off-gdrive` and offline `tf-cli portable export`/`import`).
- **Alternatives Considered:** (1) Requiring a `4 TB` external Thunderbolt NVMe + `365d` local Bronze — rejected (unnecessary hardware cost and breaks MacBook Air portability); (2) Mandatory Google Drive storage — rejected (cloud lock-in risk).
- **Quantified Consequences:** `~15×` smaller total annual footprint (`~32 GB/yr` vs `~475 GB/yr`), `3–4` full years on `256 GB` SSD (`<= 130 GB`), `5+` years on `512 GB` SSD (`<= 220 GB`), `100%` bit-exact `TickL5` round-trip, `0` wasted bytes on synthetic L5 ticks, and complete cloud independence.
- **Reversibility:** High — codecs and remotes are versioned behind `LakehouseCodec` and `StorageRemoteProfile`.
