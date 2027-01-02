# RFC-0006: Cancel-Before-Net Race Elimination Protocol for Virtual Internal Netting

- **Original ID:** `RFC-C02-02`
- **Status:** Open (design note & graduation path)
- **Component:** [C02 OMS](../spec/components/C02_oms_l5_simulator.md)
- **Owning Spec Section:** [`RFC-C02-02` — Cancel-Before-Net Race Elimination Protocol for Virtual Internal Netting](../spec/components/C02_oms_l5_simulator.md#rfc-c02-02--cancel-before-net-race-elimination-protocol-for-virtual-internal-netting)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Proposal:** When Strategy B crosses Strategy A's resting live broker limit order, never immediately book a virtual fill while Strategy A's order still sits live on NSE/BSE (otherwise the exchange could fill Strategy A at the same millisecond, creating an unhedged double position). Instead, C02 places the crossing intent into a `StpNettingPending` buffer, sends `CancelOrder`/`ModifyOrder` for Strategy A to C01, and executes the atomic double-entry virtual fill **only upon receiving broker cancel/reduce confirmation** (bounding worst-case delay to one broker RTT `~35–80 ms` with zero race risk).
