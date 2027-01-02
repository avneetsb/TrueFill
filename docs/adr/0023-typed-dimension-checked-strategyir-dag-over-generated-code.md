# ADR-0023: Typed, Dimension-Checked `StrategyIr` DAG Over Generated Code

- **Original ID:** `ADR-C04-01`
- **Status:** Proposed
- **Component:** [C04 Strategy](../spec/components/C04_automated_strategy_discovery.md)
- **Owning Spec Section:** [`ADR-C04-01` — Typed, Dimension-Checked `StrategyIr` DAG Over Generated Code](../spec/components/C04_automated_strategy_discovery.md#adr-c04-01--typed-dimension-checked-strategyir-dag-over-generated-code)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** Letting an LLM or genetic algorithm generate raw Python/Rust code introduces security risks, nondeterminism, slow compilation, and breaks AST deduplication.
- **Decision:** Express every discovered and manual strategy strictly as a typed, serializable `StrategyIr` DAG checked against `DimType` (`Price`, `Ratio`, `Bps`, `Vol`, `Count`, `Bool`) and compiled to a zero-allocation stack evaluator inside C09.
- **Alternatives Considered:** Embedded Lua or Rhai scripts (rejected: weaker dimensional safety, slower hot-path execution, harder canonical hashing).
- **Consequences:** Enables instant C14 deduplication, zero-drift live/backtest parity, human-readable UI inspection, and sub-15 µs live evaluation.
