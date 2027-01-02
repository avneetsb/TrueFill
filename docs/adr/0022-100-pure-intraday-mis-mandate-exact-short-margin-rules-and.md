# ADR-0022: 100% Pure Intraday `MIS` Mandate, Exact Short Margin Rules & `08:45 IST` Pre-Market Per-Broker Risk Derivation

- **Original ID:** `ADR-C03-05`
- **Status:** Accepted
- **Component:** [C03 RMS](../spec/components/C03_indian_rms_span_charges.md) · [SUB-C03-C16-PREMKT](../spec/subspecs/C03_C16_premarket_risk_mis_short_margins_and_top20_allocator_spec.md)
- **Owning Spec Section:** [`ADR-C03-05` — 100% Pure Intraday MIS Mandate, Exact Short Margin Rules & `08:45 IST` Pre-Market Per-Broker Risk Derivation](../spec/components/C03_indian_rms_span_charges.md#adr-c03-05--100-pure-intraday-mis-mandate-exact-short-margin-rules--0845-ist-pre-market-per-broker-risk-derivation)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** Automated overnight (`NRML`/`CNC`/`BTST`) carry creates uncontrollable gap risk, physical delivery penalties, and delayed-payment interest under SEBI's 50:50 rule. Moreover, relying solely on non-expiry SPAN understates expiry-day short-option margins (`+2%` extra ELM) and calendar-spread charges (zero relief on expiry day for both index and single-stock derivatives), and allowing trading when one broker's morning funds fetch failed leaves capital budgets blind.
- **Decision:** Disable all automated `NRML`, `CNC`, `MTF`, `BTST`, and overnight positions via the compile-time `IntradayMisOrder` typestate (`ARCH-14`, `product_type = 'MIS'`). Execute an independent `08:45:00 IST` live funds/collateral/margin fetch per broker (`Zerodha`, `Dhan`, `Fyers`) writing immutable `premarket_broker_risk_plans` (`RACE-25`: `usable_5050_margin`, `15%` `mtm_shock_buffer`, `allocatable_margin`, `daily_max_loss`, `per_trade_risk_budget`, `short_margin_haircut`) and failing closed (`0` live entries) if **any** broker fetch fails. Enforce exact short-margin proofs in `short_margin_audit_logs` (`m0024`): Zerodha EQ `max(VaR+ELM, 20%)` (`<= 5×`, hard flat `15:10 IST`), Dhan F&O `100% SPAN+ELM` + **`+2%` expiry ELM** + **zero expiry calendar-spread relief (index & single-stock)** + Hedge-Leg-First, and Fyers MCX `100% SPAN+ELM+Tender` (zero tender contracts `>= 5` trading days prior, flat `22:55–23:00 IST`).
- **Alternatives Considered:** Allowing automated overnight carry and estimating expiry margin heuristically (rejected: tail-gap and peak-margin penalty exposure).
- **Consequences:** Zero overnight carry risk, zero short-delivery auction penalties, and exact conservative margin parity (`max(local, broker_api)`). Full specification in [SUB-C03-C16-PREMARKET-MIS-TOP20](../spec/subspecs/C03_C16_premarket_risk_mis_short_margins_and_top20_allocator_spec.md).
