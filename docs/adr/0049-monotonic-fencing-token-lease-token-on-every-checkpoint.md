# ADR-0049: Monotonic Fencing Token (`lease_token`) on Every Checkpoint Commit

- **Original ID:** `ADR-C11-03`
- **Status:** Proposed
- **Component:** [C11 Jobs](../spec/components/C11_resumable_job_workflow_engine.md)
- **Owning Spec Section:** [`ADR-C11-03` — Monotonic Fencing Token (`lease_token`) on Every Checkpoint Commit](../spec/components/C11_resumable_job_workflow_engine.md#adr-c11-03--monotonic-fencing-token-lease_token-on-every-checkpoint-commit)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Status:** Accepted (Pending User Review)
- **Context:** If a worker stalls (macOS sleep, heavy GC/swap, or network partition) for more than `90 s`, the stale-lock reaper reclaims the job for another worker. When the stalled worker wakes up, a naive `UPDATE jobs SET checkpoint_json = ... WHERE job_id = $1` would silently clobber newer progress.
- **Decision:** Increment an atomic `BIGINT lease_token` on every claim and include `AND lease_token = $5` on every checkpoint commit and final completion query. Zero affected rows triggers immediate self-termination (`LeaseLostError`).
- **Alternatives Considered:** Relying solely on `worker_id` equality (rejected: fails if the same worker process restarts with the same ID and re-claims the row).
- **Consequences:** Mathematically eliminates split-brain checkpoint corruption across crashes and pauses.
