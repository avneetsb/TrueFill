# ADR-0043: PostgreSQL 17 `EXCLUDE USING gist` Bi-Temporal Tables (`valid_range` + `known_range`)

- **Original ID:** `ADR-C10-01`
- **Status:** Proposed
- **Component:** [C10 Rules](../spec/components/C10_bitemporal_market_rules_ledger.md)
- **Owning Spec Section:** [`ADR-C10-01` — PostgreSQL 17 `EXCLUDE USING gist` Bi-Temporal Tables (`valid_range` + `known_range`)](../spec/components/C10_bitemporal_market_rules_ledger.md#adr-c10-01--postgresql-17-exclude-using-gist-bi-temporal-tables-valid_range--known_range)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** Overwriteable config tables or Git YAML files fail to enforce non-overlapping history across daily ban lists, amended SEBI circulars, and multi-year tax/backtest audits.
- **Decision:** Store all changing market rules, fee schedules, income-tax rules, holidays, broker windows, and symbol lineages in PostgreSQL 17 with half-open `TSTZRANGE` columns `valid_range` and `known_range` guarded by `EXCLUDE USING gist` constraints (`btree_gist`).
- **Alternatives Considered:** (1) Versioned YAML files in Git — rejected because daily MWPL ban lists and intraday manual overrides clutter Git and lack DB-enforced overlap prevention; (2) Single valid-time column only (`effective_from`) — rejected because amended future circulars erase what TrueFill knew earlier.
- **Quantified Consequences:** Mathematically guarantees at most `1` matching row per `(key, effective_ts, knowledge_ts)` query, `0` overlapping rule corruptions, and full 10-year snapshot compilation in `< 250 ms`.
- **Reversibility:** Low — foundational schema for C03, C09, C13, and C21.
