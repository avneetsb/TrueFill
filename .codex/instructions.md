# Codex CLI Instructions — TrueFill

Canonical policy: [../AGENTS.md](../AGENTS.md).

- Start with `docs/context/{PROJECT_CONTEXT,DECISION_LEDGER,PITFALLS_LEDGER}.md`, `cargo factory context --task "<goal>" --focus <crate|service|ui> --budget 4000`, `cargo factory graph`, 22-tool MCP (`./scripts/mcp-stdio.sh`), and `.agent/cards/*.md`.
- Respect TrueFill's layered libraries-first DAG (`app-*` + `tf-*` crates -> thin `services/*` and `bins/*`; never cross-import services) and 2-crate `unsafe` quarantine (`tf-sys-apple`, `tf-shm` only).
- Enforce TrueFill domain invariants: deterministic `C09` `step()` (`ARCH-01`), fixed-point `Price(i64)`/`Paise(i64)`, bi-temporal `C10`/`C13`, 100% pure intraday `MIS` + zero CAS + Top-20 allocator (`Dhan=1`, `Zerodha=2`, `Fyers=3`), `283 B` Ed25519 certs, zero manual trade UI (`ADR-UI-06`, `ARCH-14`), triple-walled `C17` (`ARCH-04`), and `tf-chaos` banned from prod (`ARCH-03`).
- Never bypass `crates/app-pools` for DB, Redis/Valkey, HTTP, NATS, async concurrency, batched writes, or logging; reuse `app-auth`, `app-jobs`, `app-storage`, `app-notify`, `app-resilience`, `app-llm`, `app-io`, `app-audit`, `app-webhooks`, and `app_http::shutdown_signal`.
- `main` is strictly PR-only with zero bypass (squash-only linear history). Use `cargo factory tx begin <slug> --from-origin` -> `cargo factory tx pr` -> `cargo factory tx gc`. Protected guardrail changes require `Guardrail-Change: <reason>` or `allow-guardrail-change`.
- Keep `.env.example` / `AppConfig` synced (`make env-sync`), regenerate OpenAPI/TS contracts (`make contracts`), keep `Rust 1.100.1` pins aligned, update docs in the same commit (`./scripts/check-docs-freshness.sh`), track tasks in `bd` (`tf-*`), and validate with `./scripts/check-all.sh` and `cargo factory verify --json`.
