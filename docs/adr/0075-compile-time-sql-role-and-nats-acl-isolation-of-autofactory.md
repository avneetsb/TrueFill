# ADR-0075: Compile-Time, SQL-Role & NATS-ACL Isolation of AutoFactory from Live Paths

- **Original ID:** `ADR-C17-03`
- **Status:** Proposed
- **Component:** [C17 AutoFactory](../spec/components/C17_autonomous_alpha_loop.md)
- **Owning Spec Section:** [`ADR-C17-03` — Compile-Time, SQL-Role & NATS-ACL Isolation of AutoFactory from Live Paths](../spec/components/C17_autonomous_alpha_loop.md#adr-c17-03--compile-time-sql-role--nats-acl-isolation-of-autofactory-from-live-paths)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Status:** Accepted (v1)
- **Context:** Relying purely on an `if !live_mode` boolean check to prevent a research orchestrator from touching live brokerage endpoints or signing certificates is fragile against refactoring mistakes.
- **Decision:** Isolate `services/research-worker` (`autofactory`) via three orthogonal hard barriers: zero Cargo dependencies on live broker or signing crates (`arch-tests` CI lint), a least-privilege PostgreSQL role (`tf_autofactory_role` verified at startup via `PRE-C17-03`), and NATS publish ACLs denying `tf.oms.events.live`, `tf.oms.live.>`, `tf.governance.cert.sign`, `tf.broker.updates.>`, and `tf.ledger.tax.live_fills`.
- **Alternatives Considered:** (1) Shared monolithic binary with runtime flag (rejected: excessive blast radius).
- **Consequences:** Defense-in-depth proof that C17 can never bypass C18 human governance.
