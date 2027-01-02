# RFC-0025: Semi-Automated Exchange Circular PDF Draft Extractor (Human-Gated Only)

- **Original ID:** `RFC-C10-02`
- **Status:** Open (design note & graduation path)
- **Component:** [C10 Rules](../spec/components/C10_bitemporal_market_rules_ledger.md)
- **Owning Spec Section:** [`RFC-C10-02` — Semi-Automated Exchange Circular PDF Draft Extractor (v1 Shipped, Human-Gated Only)](../spec/components/C10_bitemporal_market_rules_ledger.md#rfc-c10-02--semi-automated-exchange-circular-pdf-draft-extractor-v1-shipped-human-gated-only)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Status:** Promoted into **v1 Scope** (pure-Rust `lopdf` / `pdf-extract` text extraction + optional host-native **Splash**/**oMLX** `app-llm` field structurer via `host.docker.internal:8000/v1` with `<think>` stripping & JSON Schema per `ADR-C15-05`, or legacy Ollama; hard human TOTP commit gate).
- **Extraction Pipeline:** Parses downloaded NSE/BSE/MCX/SEBI circular PDFs deterministically into candidate JSON diffs (`effective_from`, `underlying`, `rule_kind`, numeric value, `source_circular_ref`), attaches extraction confidence (`>= 0.90` recommended badge), and queues strictly as an *unapplied draft* inside the [UI Risk & Rules](../spec/components/UI_operator_command_center.md) diff review screen.
- **Hard Safety Invariant:** Zero automated DB writes; every draft requires explicit operator diff inspection + RFC 6238 TOTP sign-off before closing the prior `known_range` and inserting the new bi-temporal row.
- **Acceptance Criteria:** `>= 98%` exact field extraction across 50 historical NSE/SEBI PDF circulars (2022–2025) with `0` unapproved commits.
