# ADR-0058: Ultra-Lean ~14 GB/yr Storage v2: Lossless DeltaTickDedup, >90d Outer-Wing Option Aging (ATM ± 6) & Cold >180d ZSTD(19) Delta Packing

- **Original ID:** `ADR-C13-06`
- **Status:** Proposed
- **Component:** [C13 Lakehouse](../spec/components/C13_medallion_data_pipeline.md) · [SUB-C01-WS](../spec/subspecs/C01_segregated_ws_lanes_and_storage_v2_spec.md)
- **Owning Spec Section:** [`ADR-C13-06` — Ultra-Lean `~14 GB/yr` Storage v2: Lossless `DeltaTickDedup`, `>90d` Outer-Wing Aging (`ATM ± 6`) & Cold `>180d` `ZSTD(19)` *(Storage budget superseded by `ADR-C13-07`)*](../spec/components/C13_medallion_data_pipeline.md#adr-c13-06--ultra-lean-14-gbyr-storage-v2-lossless-deltatickdedup-90d-outer-wing-aging-atm--6--cold-180d-zstd19-storage-budget-superseded-by-adr-c13-07)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** While `ADR-C13-05` reduced storage to `~20 GB/yr` (`~17.2 GB/yr` Silver + `~2.8 GB/yr` Gold), repeated unchanged L5 snapshots, illiquid far-OTM option wings (`|offset| in 7..=10`) aged past 90 days, and `ZSTD(15)` cold partitions still left `~30%` lossless/near-lossless headroom on the table for solo-host SSD longevity.
- **Decision:** Adopt **Ultra-Lean Storage v2 (`~14 GB/yr` total = `~11.8 GB/yr` Silver + `~2.0 GB/yr` Gold + `< 120 MB/yr` permanent PG records; reduced from `~20 GB/yr`)** inside v1 ([SUB-C01-LANES-STORAGE-V2](../spec/subspecs/C01_segregated_ws_lanes_and_storage_v2_spec.md)):
  1. **Lossless `DeltaTickDedup`:** Skip unchanged L5 price/qty repeats while strictly preserving every trade volume tick (`volume_t > volume_{t-1}` / `ltq > 0`), `<= 1,000 ms` heartbeats, state-transition flags, and Blake3 seal + `dedup_skipped_count` metadata.
  2. **`>90d` Outer-Wing Option Aging:** Keep full lossless `CompactL5Codec v2` forever for `ATM ± 6` (`13` strikes × CE/PE); atomically roll unpinned outer wings (`|offset| in 7..=10`) older than `90d` down to `1m CompactL1Summary` (`_staging/` → `fsync` → Blake3/row-count verify → `rename()`).
  3. **Cold `>180d` `ZSTD(19)` + `DELTA_BINARY_PACKED` + `BYTE_STREAM_SPLIT` + `Float16`:** Rewrite cold unpinned partitions (`>180d`) at `ZSTD(19)` with `BYTE_STREAM_SPLIT` + `Float16` strictly on bounded non-monetary columns (`Int64` monetary/price/strike/GEX columns untouched per `ARCH-02`).
- **Alternatives Considered:** (1) Keeping `ZSTD(15)` and `ATM ± 10` full L5 indefinitely (`~20 GB/yr`) — rejected because it trims SSD runway from `8+` yrs to `5+` yrs on `256 GB`; (2) Dropping trade-less ticks without heartbeats — rejected (breaks staleness diagnostics).
- **Quantified Consequences:** **`8+` full years on a `256 GB` SSD**, **`16+` full years on a `512 GB` SSD**, zero loss of `ATM ± 6` full L5 fidelity, zero monetary precision loss, and `100%` intact C14/C18 snapshot-pin safety.
- **Reversibility:** High — `DeltaTickDedup` retains Blake3 lineage and aging skips pinned partitions.
