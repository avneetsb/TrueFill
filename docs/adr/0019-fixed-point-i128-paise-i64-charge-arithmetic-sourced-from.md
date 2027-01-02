# ADR-0019: Fixed-Point `i128 -> Paise(i64)` Charge Arithmetic Sourced from C10

- **Original ID:** `ADR-C03-02`
- **Status:** Proposed
- **Component:** [C03 RMS](../spec/components/C03_indian_rms_span_charges.md)
- **Owning Spec Section:** [`ADR-C03-02` — Fixed-Point `i128 -> Paise(i64)` Charge Arithmetic Sourced from C10](../spec/components/C03_indian_rms_span_charges.md#adr-c03-02--fixed-point-i128---paisei64-charge-arithmetic-sourced-from-c10)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** Floating-point (`f64`) charge math drifts across thousands of fills, and hardcoding STT/exchange rates in Rust breaks historical backtests whenever Indian Union Budgets alter rates.
- **Decision:** Store every statutory and broker rate row bi-temporally in [C10](../spec/components/C10_bitemporal_market_rules_ledger.md) and compute all charges in `tf-rms` using exact integer `i128` intermediates rounded to `Paise(i64)` with explicit GST taxable base (`brokerage + exchange_txn + sebi_fee + ipft`).
- **Alternatives Considered:** Flat 5 bps transaction-cost approximation (rejected: grossly understates option-selling STT and overstates futures).
- **Consequences:** Matches live broker contract notes to `±₹0.05` and directly powers [C21 Indian ITR Tax Accounting](../spec/components/C21_indian_itr_tax_accounting.md).
