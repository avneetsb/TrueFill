# RFC-0056: Option Chain `ATM ± 10` Completeness & Cross-Broker Divergence Scorecard

- **Original ID:** `RFC-C23-02`
- **Status:** Open (design note & graduation path)
- **Component:** [C23 Analytics](../spec/components/C23_data_analytics_and_readiness.md)
- **Owning Spec Section:** [`RFC-C23-02` — Option Chain `ATM ± 10` Completeness & Cross-Broker Divergence Scorecard](../spec/components/C23_data_analytics_and_readiness.md#rfc-c23-02--option-chain-atm--10-completeness--cross-broker-divergence-scorecard)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Problem:** Options strategies are uniquely sensitive to missing wing strikes, poor SVI wing fits, and cross-broker feed drift that simple bar-count metrics ignore.
- **Proposal:** Track `ATM ± 10` (`21` strikes × CE/PE) completeness, IV/Greeks validity, and SVI `p95`/`max` residuals daily per expiry in `option_chain_health_daily`, paired with `cross_broker_mid_diff_bps` in `feed_quality_anomalies_daily`. Future v1.5 exposes an intraday heatmap drill-down in UI View 13.
- **Target:** Daily scorecard in v1; intraday heatmap in v1.5.
