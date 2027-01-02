# RFC-0020: Counterfactual Reward Calibration Against Real L5 Slippage & C03 Charges

- **Original ID:** `RFC-C08-01`
- **Status:** Open (design note & graduation path)
- **Component:** [C08 Ledger](../spec/components/C08_decision_ledger_post_exit_rl.md)
- **Owning Spec Section:** [`RFC-C08-01` — Counterfactual Reward Calibration Against Real L5 Slippage & C03 Charges](../spec/components/C08_decision_ledger_post_exit_rl.md#rfc-c08-01--counterfactual-reward-calibration-against-real-l5-slippage--c03-charges)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Problem:** Naive counterfactual calculators use mid-price differences (`exit_price - future_high`), causing Offline RL policies to learn phantom strategies that "hold longer" or "scalp tiny ticks" that lose money once real orderbook impact and Indian STT/brokerage are paid.
- **Proposal:** Route every `exit_regret_paise` calculation and all 4 standard alternative-action replays (`WiderSL_Plus05ATR`, `TighterTrail`, `HoldToNextHorizon`, `TakeSkippedSignal`) through C02's calibrated L5 book-walking simulator and C03's date-versioned Indian statutory fee engine. Persist `sim_l5_slippage_paise` and `sim_statutory_charges_paise` alongside every alternative score so C05 RL training uses realistic net rewards.
- **Open Validation Question:** Compare simulated `HoldToNextHorizon` slippage against realized exit slippage over 30 days of live/shadow fills to confirm calibration bias stays within `±1.5 bps`.
