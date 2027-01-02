# ADR-0042: Dual-Tier WAL Durability (Local Binary `TFWL` + NATS JetStream Mirror) & Recorded Live ML Timeouts

- **Original ID:** `ADR-C09-03`
- **Status:** Proposed
- **Component:** [C09 Kernel](../spec/components/C09_unified_deterministic_kernel.md)
- **Owning Spec Section:** [`ADR-C09-03` — Dual-Tier WAL Durability (Local Binary `TFWL` + NATS JetStream Mirror) & Recorded Live ML Timeouts](../spec/components/C09_unified_deterministic_kernel.md#adr-c09-03--dual-tier-wal-durability-local-binary-tfwl--nats-jetstream-mirror--recorded-live-ml-timeouts)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** Relying solely on NATS for WAL makes local network blips fatal, whereas omitting live async ML outcomes from the WAL makes live days un-replayable.
- **Decision:** Write every live `KernelEvent` (including `Timer::MlResponse` and `5 ms` `Timer::MlTimeout`) first to a CRC32C-checksummed local NVMe `TFWL` binary WAL with periodic full-state Blake3 hashes every `10_000` events, mirrored asynchronously to NATS JetStream and archived to C13 Parquet at close.
- **Alternatives Considered:** Postgres row-per-event WAL (rejected: `100×` too slow for `250k` ticks/sec bursts).
- **Consequences:** Microsecond WAL append latency, `< 3s` crash recovery, and 100% replayable live ML fallback decisions.
