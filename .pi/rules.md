# Pi Agent Rules — TrueFill

Canonical policy: [../AGENTS.md](../AGENTS.md).

- Bootstrap with `docs/context/{PROJECT_CONTEXT,DECISION_LEDGER,PITFALLS_LEDGER}.md`, `cargo factory context --task "<goal>" --focus <crate|service|ui> --budget 4000`, `cargo factory graph`, 22-tool MCP (`./scripts/mcp-stdio.sh`), and `.agent/cards/*.md`.
- Enforce TrueFill's 7 invariants: deterministic `C09` `step()` (`ARCH-01`), fixed-point `Price(i64)`/`Paise(i64)`, 2-crate `unsafe` quarantine (`tf-sys-apple`, `tf-shm`), bi-temporal `C10`/`C13`, 100% pure intraday `MIS` + zero CAS + Top-20 allocator (`Dhan=1`, `Zerodha=2`, `Fyers=3`), `283 B` Ed25519 `TRUEFILL-CERT-V1` + zero manual trade UI (`ADR-UI-06`, `ARCH-14`), fail-closed `/tf_kill_watchdog_v1` SHM + 20 Chaos Drills (`D01..D20`).
- Reuse `app-pools`, `app-auth`, `app-jobs`, `app-storage`, `app-notify`, `app-resilience`, `app-llm`, `app-io`, `app-audit`, `app-webhooks`, `app_http::observe_router`, and `app_http::shutdown_signal`.
- `main` is strictly PR-only (zero bypass rulesets + classic branch protection, squash-only). Isolate edits with `cargo factory tx begin <slug> --from-origin` -> `cargo factory tx pr` -> `cargo factory tx gc`. Protected guardrail edits require `Guardrail-Change: <reason>` or `allow-guardrail-change`.
- Keep `.env.example` / `AppConfig` / OpenAPI contracts synced (`make env-sync`, `make contracts`), update docs in the same commit (`./scripts/check-docs-freshness.sh --staged`), track tasks in `bd` (`tf-*`), and verify with `./scripts/check-all.sh` and `cargo factory verify --json`.
