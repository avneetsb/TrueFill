# Antigravity Rules — TrueFill

Canonical policy: [../AGENTS.md](../AGENTS.md).

- Bootstrap context via `docs/context/{PROJECT_CONTEXT,DECISION_LEDGER,PITFALLS_LEDGER}.md`, `docs/ARCHITECTURE.md`, `cargo factory context --task "<goal>" --focus <crate|service|ui> --budget 4000`, `cargo factory graph`, 22-tool MCP (`./scripts/mcp-stdio.sh`), and `.agent/cards/*.md`.
- Follow the 18-stage agentic development lifecycle in `docs/lifecycle/DEVELOPMENT_LIFECYCLE.md` and `docs/lifecycle/AGENTIC_LIFECYCLE.md`.
- Query CodeGraph before implementing to eliminate redundancy; track all tasks and decisions in Beads (`bd`, prefix `tf`) matching `docs/implementation_plan/BEAD_DEPENDENCY_LEDGER.md`.
- Enforce TrueFill's 7 invariants: deterministic `C09` `step()` (`ARCH-01`), fixed-point `Price(i64)`/`Paise(i64)`, 2-crate `unsafe` quarantine (`tf-sys-apple`, `tf-shm`), bi-temporal `C10`/`C13`, pure intraday `MIS` + zero CAS + Top-20 allocator (`Dhan=1`, `Zerodha=2`, `Fyers=3`), `283 B` Ed25519 certs + zero manual trade UI (`ADR-UI-06`, `ARCH-14`), fail-closed `/tf_kill_watchdog_v1` SHM + 20 Chaos Drills (`D01..D20`), plus `crates/app-pools`, `app-auth`, `app-jobs`, `app-storage`, `app-notify`, `app-resilience`, `app-audit`, `app-webhooks`, `app_http::observe_router`, and `app_http::shutdown_signal`.
- `main` is strictly PR-only (zero bypass rulesets + classic branch protection, squash-only). Work in isolated branches/worktrees (`cargo factory tx begin --from-origin` -> `tx pr` -> `tx gc`). Guardrail edits require `Guardrail-Change: <reason>` or `allow-guardrail-change`.
- Update docs in the same commit (`./scripts/check-docs-freshness.sh`) and verify with `./scripts/check-all.sh` and `cargo factory verify --json` before opening/merging PRs.
