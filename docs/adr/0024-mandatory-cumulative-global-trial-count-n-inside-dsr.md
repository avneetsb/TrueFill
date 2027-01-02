# ADR-0024: Mandatory Cumulative Global Trial Count `N` Inside DSR

- **Original ID:** `ADR-C04-02`
- **Status:** Proposed
- **Component:** [C04 Strategy](../spec/components/C04_automated_strategy_discovery.md)
- **Owning Spec Section:** [`ADR-C04-02` — Mandatory Cumulative Global Trial Count `N` Inside DSR](../spec/components/C04_automated_strategy_discovery.md#adr-c04-02--mandatory-cumulative-global-trial-count-n-inside-dsr)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** Computing Deflated Sharpe Ratio using only a single run's trial count (`N = 50`) when 20,000 strategies were tested over prior weeks creates severe "amnesia overfitting".
- **Decision:** Every Stage-4 DSR computation must query C14's strictly monotonic `cumulative_unique_trials_n` (`N`) for the market scope and fail closed if C14 is unreachable.
- **Alternatives Considered:** Per-campaign `N` (rejected: invalidates multiple-testing statistics).
- **Consequences:** Significantly fewer strategies pass the gauntlet, drastically increasing the real-money survival rate of graduates.
