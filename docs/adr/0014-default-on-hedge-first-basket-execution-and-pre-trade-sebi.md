# ADR-0014: Default-On Hedge-First Basket Execution & Pre-Trade SEBI STP Netting

- **Original ID:** `ADR-C02-03`
- **Status:** Proposed
- **Component:** [C02 OMS](../spec/components/C02_oms_l5_simulator.md)
- **Owning Spec Section:** [`ADR-C02-03` — Default-On Hedge-First Basket Execution & Pre-Trade SEBI STP Netting](../spec/components/C02_oms_l5_simulator.md#adr-c02-03--default-on-hedge-first-basket-execution--pre-trade-sebi-stp-netting)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** Indian brokers reject short option legs lacking hedge margin, and SEBI surveillance penalizes wash/self-trades across concurrent strategies on a single account.
- **Decision:** Enforce Tier-1 hedge-first sequencing (with exact integer-floor proportional scaling on partial hedge fills) and pre-trade STP cross-checking as non-bypassable defaults inside `tf-oms`.
- **Alternatives Considered:** Parallel leg dispatch + per-strategy manual deconfliction (rejected: frequent SPAN rejections, accidental naked short exposure, and wash-trade risk).
- **Consequences:** Adds `~100–250 ms` to multi-leg entry; dramatically lowers margin rejects, saves brokerage/STT via virtual netting, and guarantees zero naked excess.
