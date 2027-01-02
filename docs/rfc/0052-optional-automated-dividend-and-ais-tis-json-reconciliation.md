# RFC-0052: Optional Automated Dividend & AIS/TIS JSON Reconciliation Helper

- **Original ID:** `RFC-C21-02`
- **Status:** Open (design note & graduation path)
- **Component:** [C21 Tax](../spec/components/C21_indian_itr_tax_accounting.md)
- **Owning Spec Section:** [`RFC-C21-02` — Automated Dividend & AIS/TIS JSON Reconciliation Helper (Promoted Into v1)](../spec/components/C21_indian_itr_tax_accounting.md#rfc-c21-02--automated-dividend--aistis-json-reconciliation-helper-promoted-into-v1)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Status:** Promoted into **v1 Scope**.
- **Design:** Local pure-Rust parser inside `crates/tf-tax` ingests the user-downloaded AIS/TIS JSON file, matches corporate dividend credits (`Sec 194`) against open C21 FIFO holdings on record dates, flags discrepancies, and adds reconciled dividend income + TDS credits directly into the Advance Tax estimator.
