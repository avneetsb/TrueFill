# ADR-0082: Single-Word `AtomicU64` Fast-Path Bitmap for Sub-10ns Hot-Path Enforcement

- **Original ID:** `ADR-C19-03`
- **Status:** Proposed
- **Component:** [C19 Kill Switch](../spec/components/C19_failsafe_kill_switch.md)
- **Owning Spec Section:** [`ADR-C19-03` — Single-Word `AtomicU64` Fast-Path Bitmap for Sub-10ns Hot-Path Enforcement](../spec/components/C19_failsafe_kill_switch.md#adr-c19-03--single-word-atomicu64-fast-path-bitmap-for-sub-10ns-hot-path-enforcement)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** Checking multiple locks, maps, or Valkey keys before every order breaks C09's deterministic budget and introduces I/O failure points.
- **Decision:** Pack Global, 5 Segment, 16 Broker, boot-lock, watchdog, and `any_strategy_killed` summary bits into one cache-line-aligned `AtomicU64` checked via a single `Acquire` load as Stage 1 of `C09::step()`.
- **Alternatives Considered:** `RwLock<KillState>` (rejected: lock contention & watchdog cross-process impossibility).
- **Consequences:** `< 5 ns` clear-path latency (`< 10 ns` SLA), zero locks, safe across OS process boundaries.
