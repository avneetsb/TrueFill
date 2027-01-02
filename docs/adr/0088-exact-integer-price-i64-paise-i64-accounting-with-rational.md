# ADR-0088: Exact Integer `Price(i64)` / `Paise(i64)` Accounting With Rational Corporate-Action Rounding

- **Original ID:** `ADR-C21-03`
- **Status:** Proposed
- **Component:** [C21 Tax](../spec/components/C21_indian_itr_tax_accounting.md)
- **Owning Spec Section:** [`ADR-C21-03` — Exact Integer `Price(i64)` / `Paise(i64)` Accounting With Rational Corporate-Action Rounding](../spec/components/C21_indian_itr_tax_accounting.md#adr-c21-03--exact-integer-pricei64--paisei64-accounting-with-rational-corporate-action-rounding)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Status:** Accepted (Pending User Review)
- **Context:** IEEE-754 `f64` floats introduce penny drift (`0.1 + 0.2 != 0.3`) across 100,000 fills and split/demerger ratios, causing spurious `> ₹1` reconciliation diffs against broker contract notes.
- **Decision:** Perform all C21 ledger math using exact `i128` intermediate integer arithmetic outputting `Price(i64)` (`1e-4`) and `Paise(i64)` (`1e-2`) with bankers' half-to-even rounding at the final paise boundary.
- **Alternatives Considered:** `f64` with rounding at display time (rejected: fails deterministic reconciliation audits).
- **Consequences:** Exact bit-for-bit reproducible rupee accounting across macOS ARM64 and Linux x86_64.
