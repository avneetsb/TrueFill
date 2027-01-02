# ADR-0050: Dual-Path P0 Direct-Fire Bypass + Durable C11 Failover Queue

- **Original ID:** `ADR-C12-01`
- **Status:** Proposed
- **Component:** [C12 Alerts](../spec/components/C12_notification_alerting_engine.md)
- **Owning Spec Section:** [`ADR-C12-01` — Dual-Path P0 Direct-Fire Bypass + Durable C11 Failover Queue](../spec/components/C12_notification_alerting_engine.md#adr-c12-01--dual-path-p0-direct-fire-bypass--durable-c11-failover-queue)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Status:** Accepted (Pending User Review)
- **Context:** A purely database-polled notification queue fails during the exact emergencies where alerts matter most (PostgreSQL lock contention, disk-full WAL stall, or container restart).
- **Decision:** Route `P0` alerts over an in-memory async direct-fire path triggered straight from NATS Core (`tf.kill.latch`, `tf.alerts.emit.p0`) *in parallel* with durable PostgreSQL persistence and C11 Lane 1 retry tracking.
- **Alternatives Considered:** Postgres-only outbox poller (rejected: breaks when Postgres is the failing component); fire-and-forget without persistence (rejected: loses audit trail and 120s escalation loop).
- **Consequences:** Sub-2-second `P0` delivery even under total Postgres unavailability, paired with full auditability once DB writes succeed.
