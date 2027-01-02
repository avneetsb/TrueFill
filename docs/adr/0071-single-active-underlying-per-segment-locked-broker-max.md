# ADR-0071: Single Active Underlying Per Segment-Locked Broker (`MAX_ACTIVE_UNDERLYINGS_PER_BROKER = 1`)

- **Original ID:** `ADR-C16-04`
- **Status:** Superseded by `ADR-C16-05`
- **Component:** [C16 Constraints](../spec/components/C16_user_constraints_policy_engine.md)
- **Owning Spec Section:** [`ADR-C16-04` — [SUPERSEDED by ADR-C16-05] Single Active Underlying Per Segment-Locked Broker (`MAX_ACTIVE_UNDERLYINGS_PER_BROKER = 1`)](../spec/components/C16_user_constraints_policy_engine.md#adr-c16-04--superseded-by-adr-c16-05-single-active-underlying-per-segment-locked-broker-max_active_underlyings_per_broker--1)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Status:** **SUPERSEDED by `ADR-C16-05`** (retained strictly for historical decision lineage).
- **Context:** Originally restricted each segment-locked broker (`Dhan = 1` NFO/BFO, `Zerodha = 2` NSE/BSE Cash EQ, `Fyers = 3` MCX COM) to `MAX_ACTIVE_UNDERLYINGS_PER_BROKER = 1` to avoid capital fragmentation.
- **Decision (Superseded):** Rejected concurrent multi-symbol openings via `BlockReason::BrokerSingleSymbolLock`. Replaced by `ADR-C16-05`, which unlocks Top-20 ranked intraday `MIS` conviction ideas per broker gated by `min_conviction_bps = 7_500`, `allocatable_margin`, `daily_max_loss` headroom, pairwise correlation `<= 0.65`, and rate-limit budgets.
