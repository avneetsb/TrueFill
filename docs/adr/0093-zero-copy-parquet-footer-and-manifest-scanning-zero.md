# ADR-0093: Zero-Copy Parquet Footer & Manifest Scanning (Zero Duplicated Ticks, `< 15 MB/yr` PG Rollups)

- **Original ID:** `ADR-C23-02`
- **Status:** Proposed
- **Component:** [C23 Analytics](../spec/components/C23_data_analytics_and_readiness.md)
- **Owning Spec Section:** [`ADR-C23-02` — Zero-Copy Parquet Footer & Manifest Scanning (Zero Duplicated Ticks, `< 15 MB/yr` PG Rollups)](../spec/components/C23_data_analytics_and_readiness.md#adr-c23-02--zero-copy-parquet-footer--manifest-scanning-zero-duplicated-ticks--15-mbyr-pg-rollups)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Status:** Accepted (v1)
- **Context:** Copying tick data or per-minute summaries for 650+ symbols into PostgreSQL would bloat the single-host SSD past the `256 GB` cap (`< 2.5 GB` active PG target).
- **Decision:** Scan exclusively Parquet footers (`ParquetMetaData` row-group stats, min/max, null counts) and C13 BLAKE3 manifests without materializing tick arrays; persist daily per-symbol rows only for the `42` Tier-A/B underlyings and compact `__TIER_C_AGG__` segment rows for Tier-C, keeping all 5 C23 tables under **`15 MB/yr`**.
- **Alternatives Considered:** (1) Full `DataFusion` table scans every night (rejected: high I/O and unnecessary RAM spikes). (2) Store 1m bar coverage per symbol for all 650 Tier-C stocks in PG (rejected: `~31 MB/yr` wastes budget on rarely inspected symbols).
- **Consequences:** `< 12 s` nightly scans, `0` duplicated ticks, and `~13.0–14.3 MB/yr` total PG footprint.
