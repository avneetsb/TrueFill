# ADR-0048: Mandatory Live-Market & Resource-Pressure Preemption for Lane 3 Heavy Research

- **Original ID:** `ADR-C11-02`
- **Status:** Proposed
- **Component:** [C11 Jobs](../spec/components/C11_resumable_job_workflow_engine.md)
- **Owning Spec Section:** [`ADR-C11-02` — Mandatory Live-Market & Resource-Pressure Preemption for Lane 3 Heavy Research](../spec/components/C11_resumable_job_workflow_engine.md#adr-c11-02--mandatory-live-market--resource-pressure-preemption-for-lane-3-heavy-research)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Status:** Accepted (Pending User Review)
- **Context:** Running multi-core backtest sweeps, Parquet Zstd compactions, or Metal GPU training during NSE/BSE/MCX trading hours or under Unified Memory/NVMe stress causes memory bandwidth contention, thermal throttling, and NVMe I/O queues that degrade [C09](../spec/components/C09_unified_deterministic_kernel.md) tick-to-order tail latency.
- **Decision:** Enforce a coordinated pre-market shutdown (`08:40 IST` C17 soft-stop of new trials -> `08:45 IST` `NSE_OPEN - 30m` C11 cooperative pause with `30 s` grace, followed by `SIGTERM` at `+30 s` and `SIGKILL` at `+40 s`) plus immediate Lane 3 pause whenever C15 emits `MEMORYPRESSURE_CRITICAL` on `tf.compute.telemetry` or C13 reports `tf:lakehouse:disk:free_pct < 15.0`. An explicit opt-in flag (`workflow.lane3.allow_ecore_live_override = true`) restricts Lane 3 strictly to Apple Silicon E-cores (`ThreadQosRole::BatchResearch` / `QOS_CLASS_UTILITY`) with Metal GPU disabled.
- **Alternatives Considered:** Unthrottled 24x7 research workers (rejected: unacceptable live tail-latency jitter); hard OS-level `SIGSTOP` without checkpointing (rejected: leaves open Postgres locks and stale leases).
- **Consequences:** Guaranteed P-core isolation during market hours while utilizing 100% of overnight and weekend Apple Silicon hardware.
