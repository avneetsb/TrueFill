# ADR-0087: Date-Versioned Tax Rules in C10 + Immutable Versioned FY Locking

- **Original ID:** `ADR-C21-02`
- **Status:** Proposed
- **Component:** [C21 Tax](../spec/components/C21_indian_itr_tax_accounting.md)
- **Owning Spec Section:** [`ADR-C21-02` — Date-Versioned Tax Rules in C10 + Immutable Versioned FY Locking](../spec/components/C21_indian_itr_tax_accounting.md#adr-c21-02--date-versioned-tax-rules-in-c10--immutable-versioned-fy-locking)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Status:** Accepted (Pending User Review)
- **Context:** Indian tax rates, exemptions, and audit thresholds change via annual Finance Acts and mid-year Union Budgets (e.g., 23 Jul 2024). Retroactively changing formulas or editing filed FY rows breaks audit traceability during Income Tax scrutiny years later.
- **Decision:** Source every tax rate, exemption limit, surcharge cap, and audit threshold from [C10](../spec/components/C10_bitemporal_market_rules_ledger.md) `as_of(transfer_date)`, and lock reconciled Financial Years into immutable versioned `tax_fy_snapshots` rows with SHA-256 manifests signed in `app-audit`.
- **Alternatives Considered:** Hardcoded constants per software release (rejected: breaks recomputation of historical FYs and mid-FY Budget transitions).
- **Consequences:** Deterministic historical reproducibility matching every filed original and revised ITR.
