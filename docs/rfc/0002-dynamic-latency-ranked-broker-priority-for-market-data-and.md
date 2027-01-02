# RFC-0002: Dynamic Latency-Ranked Broker Priority for Market Data & Certified Execution

- **Original ID:** `RFC-C01-01`
- **Status:** Open (design note & graduation path)
- **Component:** [C01 Brokers](../spec/components/C01_broker_gateway_market_data.md)
- **Owning Spec Section:** [`RFC-C01-01` — Dynamic Latency-Ranked Broker Priority for Market Data & Certified Execution](../spec/components/C01_broker_gateway_market_data.md#rfc-c01-01--dynamic-latency-ranked-broker-priority-for-market-data--certified-execution)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Open Parameters:** Rolling window length `W` (candidate: `60 s` vs `300 s`), health score weights `(w_feed_p95 = 0.40, w_rtt_p95 = 0.30, w_bad_ticks = 0.20, w_disconnects = 0.10)`, minimum score lead `delta_H = 10.0` before shifting default read broker, and hysteresis cooldown `300 s`.
- **Experimental Protocol:** Run in shadow-logging mode across 30 live trading days comparing actual fastest-arrival win rate against dynamically ranked primary broker while restricting any future order-routing hints strictly to `(Strategy x Broker)` pairs holding valid [C18](../spec/components/C18_lifecycle_broker_approval_gates.md) Promotion Certificates.
- **Graduation Criteria:** Reduces median tick arrival latency by `>= 15%` with `<= 2` broker switches per trading day and zero C18 certificate violations across 30 consecutive market days.
