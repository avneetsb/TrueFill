# ADR-0062: Atomic PostgreSQL Lease Claim Paired with Valkey O(1) Read-Through Cache

- **Original ID:** `ADR-C14-03`
- **Status:** Proposed
- **Component:** [C14 Registry](../spec/components/C14_permutation_search_registry.md)
- **Owning Spec Section:** [`ADR-C14-03` — Atomic PostgreSQL Lease Claim Paired with Valkey O(1) Read-Through Cache](../spec/components/C14_permutation_search_registry.md#adr-c14-03--atomic-postgresql-lease-claim-paired-with-valkey-o1-read-through-cache)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Status:** Accepted (v1)
- **Context:** Checking Valkey alone creates race windows when 16 parallel workers submit identical candidates simultaneously, while querying PostgreSQL on every cache hit adds avoidable round-trip latency during massive sweeps.
- **Decision:** Use Valkey (`tf:registry:fp:{blake3_hex}`) purely as a `< 0.5 ms` read-through cache for immutable terminal verdicts, and enforce concurrency exclusivity strictly through PostgreSQL `INSERT ... ON CONFLICT (fingerprint) DO NOTHING RETURNING trial_id` with a 30-minute renewable lease.
- **Alternatives Considered:** (1) Valkey Redlock as sole authority (rejected: loses durability across Redis/Valkey restarts and complicates atomic `global_n` transactions).
- **Consequences:** Sub-millisecond dedup on hits AND ACID single-execution guarantee across crashes and parallel workers.
