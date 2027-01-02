# ADR-0018: Dual-Truth Margin Enforcement (`max(Local SPAN, Live Broker Margin)`)

- **Original ID:** `ADR-C03-01`
- **Status:** Proposed
- **Component:** [C03 RMS](../spec/components/C03_indian_rms_span_charges.md)
- **Owning Spec Section:** [`ADR-C03-01` — Dual-Truth Margin Enforcement (`max(Local SPAN, Live Broker Margin)`)](../spec/components/C03_indian_rms_span_charges.md#adr-c03-01--dual-truth-margin-enforcement-maxlocal-span-live-broker-margin)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** Calling broker REST margin-calculator endpoints before every order adds `80–250 ms` of latency, exhausts broker rate limits, and is impossible in multi-year backtests. Conversely, local SPAN alone can lag mid-day broker haircut changes.
- **Decision:** Run exact 16-scenario local SPAN inside `tf-rms` for sub-100µs pre-trade gating and 100% backtest parity; in Live mode, sync broker `margins()` every `15s` and enforce `max(local_total_margin, broker_used_margin)`.
- **Alternatives Considered:** Broker REST margin call per order (rejected: breaks latency and backtests); local SPAN without live broker reconciliation (rejected: blind to ad-hoc broker haircuts or manual phone trades).
- **Consequences:** Combines sub-100µs speed with real-world safety; guarantees TrueFill never under-estimates margin.
