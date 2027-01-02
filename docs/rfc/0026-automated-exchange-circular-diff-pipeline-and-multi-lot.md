# RFC-0026: Automated Exchange Circular Diff Pipeline & Multi-Lot Coexistence Replay

- **Original ID:** `RFC-C10-03`
- **Status:** Open (design note & graduation path)
- **Component:** [C10 Rules](../spec/components/C10_bitemporal_market_rules_ledger.md) · [SUB-C10-HIST](../spec/subspecs/C10_historical_rules_2021_2026_and_auto_updater_spec.md)
- **Owning Spec Section:** [`RFC-C10-03` — Automated Exchange Circular Diff Pipeline & Multi-Lot Coexistence Replay](../spec/components/C10_bitemporal_market_rules_ledger.md#rfc-c10-03--automated-exchange-circular-diff-pipeline--multi-lot-coexistence-replay)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Open Parameters:** `lopdf` extraction confidence floor (`0.90` vs `0.95`), multi-lot coexistence lookback horizon (`12` vs `18` months of concurrent quarterly/half-yearly expiries), and hourly poll jitter (`±120 s`).
- **Experimental Protocol:** Replay historical circular archives (`2021–2026`, incl. `NSE/FAOP/70616`, SEBI May 26, 2025 expiry shift, and Oct 30, 2026 BSE notice) through the `18`-source diff engine measuring precision/recall on candidate JSON diffs and zero duplicate SHA-256 receipts.
- **Graduation Criteria:** `>= 98%` exact deterministic diff accuracy on lot/expiry/fee notices, `0` false auto-applies on structural changes, and `100%` contract-series exactness across multi-lot coexistence backtests.
