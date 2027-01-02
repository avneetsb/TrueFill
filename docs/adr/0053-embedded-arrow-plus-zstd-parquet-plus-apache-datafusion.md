# ADR-0053: Embedded Arrow + Zstd Parquet + Apache DataFusion Instead of External OLAP DB

- **Original ID:** `ADR-C13-01`
- **Status:** Proposed
- **Component:** [C13 Lakehouse](../spec/components/C13_medallion_data_pipeline.md)
- **Owning Spec Section:** [`ADR-C13-01` — Embedded Arrow + Zstd Parquet + Apache DataFusion Instead of External OLAP DB](../spec/components/C13_medallion_data_pipeline.md#adr-c13-01--embedded-arrow--zstd-parquet--apache-datafusion-instead-of-external-olap-db)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** Running a separate ClickHouse, QuestDB, or TimescaleDB cluster alongside PostgreSQL, Valkey, NATS, and Metal ML workers consumes gigabytes of Unified Memory on Apple Silicon and adds network serialization latency between storage and research engines.
- **Decision:** Store Silver and Gold layers as Zstd-compressed Apache Parquet files (`DELTA_BINARY_PACKED` + `RLE_DICTIONARY`, `128 MiB`/`500k` row groups) on local NVMe and query them in-process via pure-Rust **Apache DataFusion** with `16_384`-byte `PageAlignedAllocator` Arrow buffers feeding [C15](../spec/components/C15_apple_silicon_compute_engine.md) zero-copy Metal reads.
- **Alternatives Considered:** (1) PostgreSQL TimescaleDB hypertables — rejected (3–5x larger disk footprint and slower wide L5 option-chain scans); (2) ClickHouse Docker container — rejected (extra C++ daemon competing for unified RAM and complex non-Rust backup/snapshot hashing).
- **Quantified Consequences:** `~44×` `CompactL5Codec` v2 compression ratio (`~5.8 B/row`, `ZSTD(9)`/`ZSTD(15)`), `< 500 ms` full-day NIFTY option-chain scan, zero external OLAP daemon RAM overhead, and trivial Blake3 Merkle snapshot hashing over immutable files.
- **Reversibility:** Medium — query callers interact through `tf-lakehouse::query` rather than direct file paths.
