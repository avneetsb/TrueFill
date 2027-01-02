# ADR-0015: Mandatory Collared Marketable Limit Orders (`MPP`) & Exchange-Resident `Disaster SL-L` Mirror (Zero Blind Market Orders / Zero Unprotected Disconnects)

- **Original ID:** `ADR-C02-04`
- **Status:** Proposed
- **Component:** [C02 OMS](../spec/components/C02_oms_l5_simulator.md) · [SUB-EXEC-RL](../spec/subspecs/C02_C05_C17_exec_hardening_and_closed_loop_rl_spec.md)
- **Owning Spec Section:** [`ADR-C02-04` — Mandatory Collared Marketable Limit (`MPP`) & Zero Blind `MARKET` Orders](../spec/components/C02_oms_l5_simulator.md#adr-c02-04--mandatory-collared-marketable-limit-mpp--zero-blind-market-orders)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** SEBI's retail algorithmic trading circular restricts blind market orders on exchanges, and illiquid Indian option strikes routinely print freak fills when hit with unprotected `MARKET` orders.
- **Decision:** Prohibit blind `MARKET` orders across all live broker adapters (`Dhan`, `Zerodha`, `Fyers`), converting every aggressive order (including `EmergencyFlatten`) into a tick-rounded Collared Marketable Limit (`MPP`) bounded by `max(tick*2, min(spread*2, ltp*mpp_bps/10000))` and clamped inside exchange circuit bands.
- **Alternatives Considered:** Raw `MARKET` orders for speed (rejected: violates SEBI algo norms and exposes thin strikes to extreme freak slippage).
- **Consequences:** Bounded worst-case execution slippage and full SEBI compliance; handled deterministically via the 3-step chase ladder.
