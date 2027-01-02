# RFC-0027: 90-Day Job Checkpoint Retention & C13 Parquet Cold Archival

- **Original ID:** `RFC-C11-01`
- **Status:** Open (design note & graduation path)
- **Component:** [C11 Jobs](../spec/components/C11_resumable_job_workflow_engine.md)
- **Owning Spec Section:** [`RFC-C11-01` — 90-Day Job Checkpoint Retention & C13 Parquet Cold Archival](../spec/components/C11_resumable_job_workflow_engine.md#rfc-c11-01--90-day-job-checkpoint-retention--c13-parquet-cold-archival)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Problem:** Retaining millions of completed `jobs` and `job_dag_runs` rows indefinitely in PostgreSQL 17 bloats B-tree indexes and slows vacuum cycles.
- **Proposal:** Schedule a weekly Lane 2 C11 maintenance job (`FIXED_IST(03:00);CATCHUP=COALESCE_LATEST` on Sundays) that exports terminal `SUCCEEDED`, `CANCELLED`, and `SKIPPED_HOLIDAY` rows older than `90 days` into partitioned Zstd Parquet files under [C13](../spec/components/C13_medallion_data_pipeline.md) (`gold/platform_ops/jobs/year=YYYY/month=MM/`), verifies row count and SHA-256 checksum, and then deletes archived rows in `5,000`-row chunks. Unreplayed `job_dlq` rows are never pruned.
