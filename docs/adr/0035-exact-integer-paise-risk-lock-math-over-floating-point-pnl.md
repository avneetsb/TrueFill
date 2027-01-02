# ADR-0035: Exact Integer Paise Risk-Lock Math Over Floating-Point PnL Checks

- **Original ID:** `ADR-C07-03`
- **Status:** Proposed
- **Component:** [C07 Position](../spec/components/C07_position_management.md)
- **Owning Spec Section:** [`ADR-C07-03` — Exact Integer Paise Risk-Lock Math Over Floating-Point PnL Checks](../spec/components/C07_position_management.md#adr-c07-03--exact-integer-paise-risk-lock-math-over-floating-point-pnl-checks)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** Floating-point accumulation across multi-tranche partial closes, Indian STT/stamp rounding, and multi-leg option rolls introduces paise drift and off-by-one stop errors.
- **Decision:** Perform all tranche accounting, House-Money lock inequalities, Free-Trade conversion checks, and realized PnL attribution strictly in integer `Price(i64)` (`10_000` scale) and `Paise(i64)` (`₹1.00 = 100`).
- **Alternatives Considered:** `f64` position accounting (rejected: rounding drift vs C03 fees and C21 FIFO tax lots).
- **Consequences:** Bit-exact reconciliation with C02 fills, C03 charges, C08 ledger, and C21 ITR tax accounting.
