# ADR-0045: Compiled Immutable `Arc<RulesSnapshot>` with Blake3 Hash Pinning

- **Original ID:** `ADR-C10-03`
- **Status:** Proposed
- **Component:** [C10 Rules](../spec/components/C10_bitemporal_market_rules_ledger.md)
- **Owning Spec Section:** [`ADR-C10-03` — Compiled Immutable `Arc<RulesSnapshot>` with Blake3 Hash Pinning](../spec/components/C10_bitemporal_market_rules_ledger.md#adr-c10-03--compiled-immutable-arcrulessnapshot-with-blake3-hash-pinning)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** Executing SQL queries inside [C09 Kernel](../spec/components/C09_unified_deterministic_kernel.md) during live trading or million-tick backtests would destroy determinism and add millisecond latency.
- **Decision:** Compile PostgreSQL bi-temporal tables into a read-only sorted in-memory `RulesSnapshot` (`< 32 MiB`) hashed with Blake3 (`rules_snapshot_hash`), hot-swapped atomically via `ArcSwap` on `tf.rules.snapshot.updated`.
- **Alternatives Considered:** (1) Valkey lookup per tick — rejected (`~200 µs` network hop and breaks offline backtest determinism); (2) Direct SQLx queries — rejected (`> 1 ms` latency and non-deterministic if DB mutates mid-backtest).
- **Quantified Consequences:** `< 100 ns` p99 point-in-time lookup, zero runtime DB dependency on the hot trading path, and cryptographic reproducibility pinned into [C13](../spec/components/C13_medallion_data_pipeline.md) snapshots and [C18](../spec/components/C18_lifecycle_broker_approval_gates.md) dossiers.
- **Reversibility:** High — hidden behind `RulesProvider` trait.
