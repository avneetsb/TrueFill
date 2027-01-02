# ADR-0034: Discrete C08 Ledger Attribution for Every Adjustment Event

- **Original ID:** `ADR-C07-02`
- **Status:** Proposed
- **Component:** [C07 Position](../spec/components/C07_position_management.md)
- **Owning Spec Section:** [`ADR-C07-02` — Discrete C08 Ledger Attribution for Every Adjustment Event](../spec/components/C07_position_management.md#adr-c07-02--discrete-c08-ledger-attribution-for-every-adjustment-event)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** Collapsing pyramid fills, scale-outs, option rolls, and Delta hedges into one aggregate trade PnL hides whether active management helped or hurt after brokerage and STT.
- **Decision:** Publish every C07 action (executed or blocked) as a separate typed event on `tf.ledger.events` mapped deterministically into [C08 `trade_actions`](../spec/components/C08_decision_ledger_post_exit_rl.md) so reporting cleanly attributes `Base Entry PnL` vs `Pyramid Alpha` vs `Scale-Out Alpha` vs `Option Roll/Hedge Alpha`.
- **Alternatives Considered:** Tracking net position PnL only (rejected: masks unprofitable over-management).
- **Consequences:** Enables rigorous ablation in C14/C17 so C07 playbooks earn their keep purely on net-of-cost evidence.
