# ADR-0017: Zero CAS Windows, Strict Contiguous Intraday Sessions & Unified Backtest Rate-Limit Governor

- **Original ID:** `ADR-C02-06`
- **Status:** Accepted
- **Component:** [C02 OMS](../spec/components/C02_oms_l5_simulator.md) · [SUB-C03-C16-PREMKT](../spec/subspecs/C03_C16_premarket_risk_mis_short_margins_and_top20_allocator_spec.md)
- **Owning Spec Section:** [`ADR-C02-06` — Zero CAS Windows, Strict Contiguous Intraday Sessions & Unified Backtest Rate-Limit Governor](../spec/components/C02_oms_l5_simulator.md#adr-c02-06--zero-cas-windows-strict-contiguous-intraday-sessions--unified-backtest-rate-limit-governor)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** Non-contiguous Call Auction Sessions (`09:00–09:15` Pre-Open CAS, Special Pre-Open, `15:30–15:45` CAS, `15:40–16:00` Post-Close, MCX Pre-Open) exhibit erratic auction fills and zero reliable stop-loss depth, while backtests and ML training runs without live broker rate-limit simulation learn un-executable high-frequency order bursts that trigger Fyers 3-breach/day bans or SEBI `OTR 35:1` penalties.
- **Decision:** Enforce compile-time `IntradayMisOrder` (`ARCH-14`, `product_type = 'MIS'`, zero automated `NRML`/`CNC`/`MTF`/`BTST` orders) and reject all CAS/auction/PCA/T2T/ASM/GSM entries across Backtest, Paper, and Live — restricting entries strictly to contiguous safe windows (`Zerodha 09:20–14:45` flat `15:05–15:10`; `Dhan 09:20–14:45` flat `15:05–15:10` / expiry `15:00–15:05`; `Fyers 09:10–22:30` flat `22:55–23:00`). Embed one identical token-bucket governor (`rate_limit_simulation_profiles`, `rate_limit_audit_snapshots`, `m0024`) enforcing Zerodha (`10 ord/s`, `3 hist/s`, `1 quote/s`), Dhan (`10 ord/s`, `20 non-trade/s`, `250/min`, `1,000/hr`, `7,000/day`), Fyers (`10 ord/s`, `200/min` Std / `500/min` Prime, `100k/day` / `500k/day`, `80%` guard), and SEBI (`< 10 ord/s`, `OTR <= 35:1` hard / `<= 20:1` target) identically in `C02`/`C09` backtests, `C05` ML reward shaping, Paper, and Live. Coordinate sequentially with `RACE-26` Top-20 decreasing-conviction reservation.
- **Alternatives Considered:** Simulating unlimited OPS in backtests and throttling only in live C01 adapters (rejected: creates severe research-to-live drift and trains ML policies that immediately trip broker bans).
- **Consequences:** 100% session-window and rate-limit parity across all 5 execution modes; verified by C20 Drills `D19` and `D20` (`20/20` drills). Full specification in [SUB-C03-C16-PREMARKET-MIS-TOP20](../spec/subspecs/C03_C16_premarket_risk_mis_short_margins_and_top20_allocator_spec.md).
