# ADR-0038: Telescoping Integer Attribution Waterfall with Zero-Paise Invariant Gate

- **Original ID:** `ADR-C08-03`
- **Status:** Proposed
- **Component:** [C08 Ledger](../spec/components/C08_decision_ledger_post_exit_rl.md)
- **Owning Spec Section:** [`ADR-C08-03` — Telescoping Integer Attribution Waterfall with Zero-Paise Invariant Gate](../spec/components/C08_decision_ledger_post_exit_rl.md#adr-c08-03--telescoping-integer-attribution-waterfall-with-zero-paise-invariant-gate)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Status:** Accepted (v1)
- **Context:** Floating-point PnL decomposition routinely produces `₹0.03`–`₹1.40` unexplained residuals across multi-leg option pyramids and partial exits, eroding operator trust and complicating tax reconciliation against C21.
- **Decision:** Compute all 6 attribution buckets in exact `i128 -> Paise(i64)` integer arithmetic using telescoping mid-price differences where `l5_slippage_paise` captures the exact integer difference between theoretical mid-price fills and realized fill cashflows. Enforce `BaseSignal + RegimeRouting + MlEntryExit + PositionMgmt - L5Slippage - StatutoryCharges == NetPnL` in both Rust (`verify_zero_discrepancy`) and PostgreSQL (`CHECK` constraint).
- **Alternatives Considered:** (1) Independent `f64` bucket estimates with a `"misc/rounding"` plug bucket (rejected: hides real accounting bugs).
- **Consequences:** Guaranteed `0 paise` attribution discrepancy on every single trade, from simple equity scalps to 4-leg rolled option spreads.
