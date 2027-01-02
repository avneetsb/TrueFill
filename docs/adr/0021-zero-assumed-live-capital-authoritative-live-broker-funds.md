# ADR-0021: Zero Assumed Live Capital — Authoritative Live Broker Funds, Margin, Positions & Holdings Gate

- **Original ID:** `ADR-C03-04`
- **Status:** Proposed
- **Component:** [C03 RMS](../spec/components/C03_indian_rms_span_charges.md)
- **Owning Spec Section:** [`ADR-C03-04` — Zero Assumed Live Capital — Authoritative Live Broker Funds, Margin, Positions & Holdings Gate](../spec/components/C03_indian_rms_span_charges.md#adr-c03-04--zero-assumed-live-capital--authoritative-live-broker-funds-margin-positions--holdings-gate)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** Hardcoded or statically configured `deployable_capital_paise` drifts immediately from real broker account reality whenever funds are added/withdrawn, pledged haircuts change, manual phone trades occur, or CNC holdings settle.
- **Decision:** Remove static `deployable_capital_paise` from live RMS/OMS decisioning (retaining `backtest_initial_capital_paise` strictly for offline sims plus an optional `optional_max_deploy_cap_paise` ceiling). Fetch authoritative `LiveBrokerAccountState` (`available_cash_paise`, `collateral_margin_paise`, `utilized_margin_paise`, `free_margin_paise`, `live_positions[]`, `live_holdings[]`, `fetched_at_ns`) from `Dhan`, `Zerodha`, and `Fyers` at boot (`08:45 IST`), every `15 s` (`TTL <= 30 s`), and synchronously (`<= 5 s` freshness) before every `OrderIntent::Opening`/`ScaleIn`. Any state stale `> 30 s` fails closed with `BlockReason::StaleBrokerCapital` (`RiskRejectCode::StaleBrokerCapital = 503`).
- **Alternatives Considered:** Static config capital with manual operator edits (rejected: guarantees drift, margin rejections, and short-delivery auctions).
- **Consequences:** Live sizing, SEBI 50:50 checks, 100% cash option-buy checks, and Zerodha CNC holdings checks always reflect real broker truth.
