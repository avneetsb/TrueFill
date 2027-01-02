# RFC-0012: Regime-Stratified IC Feature Selection Prior

- **Original ID:** `RFC-C04-02`
- **Status:** Open (design note & graduation path)
- **Component:** [C04 Strategy](../spec/components/C04_automated_strategy_discovery.md)
- **Owning Spec Section:** [`RFC-C04-02` — Regime-Stratified IC Feature Selection Prior](../spec/components/C04_automated_strategy_discovery.md#rfc-c04-02--regime-stratified-ic-feature-selection-prior)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Proposal:** Rather than selecting features solely on unconditional full-sample IC (which hides regime-conditional edges such as negative-GEX breakouts or positive-GEX mean reversion), compute `feature_ic_stats` conditioned on each C06 Macro and Intraday regime and feed regime-tagged feature priors directly into evolutionary subtree mutation when targeting underserved C06 cells.
