# ADR-0073: Autonomous Discovery Through `PAPER_SHADOW`, Human-Sovereign Live Capital

- **Original ID:** `ADR-C17-01`
- **Status:** Proposed
- **Component:** [C17 AutoFactory](../spec/components/C17_autonomous_alpha_loop.md)
- **Owning Spec Section:** [`ADR-C17-01` — Autonomous Discovery Through `PAPER_SHADOW`, Human-Sovereign Live Capital](../spec/components/C17_autonomous_alpha_loop.md#adr-c17-01--autonomous-discovery-through-paper_shadow-human-sovereign-live-capital)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Status:** Accepted (v1)
- **Context:** Automating discovery, testing, ablation, and paper-shadow incubation multiplies research productivity for a solo operator, but unattended promotion to live capital exposes real money to subtle data bugs, regime traps, and silent overfitting.
- **Decision:** Authorize C17 to run Stages 1–6 autonomously (ending in zero-capital `PAPER_SHADOW`), and terminate Stage 7 strictly at creating an `OPEN` C18 Promotion Dossier (`from_stage = 'PAPER_SHADOW'`, `target_stage = 'MICRO_LIVE'`) + C12 P1 `GOVERNANCE_PROMOTION_DOSSIER_READY` alert requiring human TOTP approval.
- **Alternatives Considered:** (1) Unattended auto-promotion to Micro-Live (rejected: unacceptable solo-capital tail risk). (2) Fully manual scripting of every stage (rejected: unsustainable nightly operational burden).
- **Consequences:** Machine-speed overnight alpha pipeline combined with 100% human judgment on real capital.
