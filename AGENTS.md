# AGENTS.md — TrueFill Canonical Agentic Engineering Rules

This file is the single source of truth for **all** coding agents working in **TrueFill**
(Pi, Codex, Claude Code, Antigravity, GitHub Copilot, Cursor, OpenHands, and future agents).

## 0. Fast Context Bootstrap
Before starting work, read:
1. [docs/context/PROJECT_CONTEXT.md](docs/context/PROJECT_CONTEXT.md) — live map of TrueFill `tf-*` + `app-*` crates, services, DB, storage/broker envelopes, and routes.
2. [docs/context/DECISION_LEDGER.md](docs/context/DECISION_LEDGER.md) — compact history of *why* decisions were made (`93` ADRs, `58` RFCs).
3. [docs/context/PITFALLS_LEDGER.md](docs/context/PITFALLS_LEDGER.md) — solved Indian-market, regulatory, concurrency, and runtime pitfalls so agents never repeat past mistakes.
4. [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) & [docs/STYLE_GUIDE.md](docs/STYLE_GUIDE.md) — system constants, `< 36.21 µs` kernel budget, `102` Paper UI screens, and lint/doc rules.
5. For focused sessions: run `cargo factory context --task "<goal>" --focus <crate|service|ui> --budget 4000`, `cargo factory graph --symbol <name>` for blast radius, `cargo factory patch` for surgical edits, connect the 22-tool stdio MCP server (`./scripts/mcp-stdio.sh`, `.mcp.json`), consult `.agent/cards/*.md`, and verify with `./scripts/policy-proxy.sh --base origin/main && cargo factory verify --json`.

Use risk-tiered tracks from [docs/factory/SOFTWARE_FACTORY.md](docs/factory/SOFTWARE_FACTORY.md) and hexagonal boundaries from [docs/factory/HEXAGONAL_ARCHITECTURE.md](docs/factory/HEXAGONAL_ARCHITECTURE.md) (Domain -> Ports -> Adapters -> Driving Surfaces).

Docs layout: component specs, sub-specs, and pillars live in [docs/spec/](docs/spec/README.md) (`components/`, `subspecs/`, `pillars/`); every domain ADR/RFC is a standalone record in [docs/adr/](docs/adr/README.md) / [docs/rfc/](docs/rfc/README.md), catalogued (with original IDs such as `ADR-C19-01`) in [docs/adr/ADR_RFC_INDEX.md](docs/adr/ADR_RFC_INDEX.md).

## 1. Non-Negotiable TrueFill Architecture & Safety Invariants
- **One Engine Rule (`C09`, `ARCH-01`):** Backtest, ML training, optimization, paper, and live trading execute the exact same pure-Rust `tf-kernel::step()` state machine (`BTreeMap`-only state; zero ambient clocks, `HashMap`, `thread_rng`, `std::fs`, `std::net`, `std::env`, or `tokio::time::sleep`).
- **Fixed-Point Money & Precision:** Use `Price(i64)` (`1e-4` INR) and `Paise(i64)` (`1e-2` INR) with `i128` intermediates; never use floating-point for cash, prices, strikes, GEX, margins, charges, or taxes. Reject `NaN` and saturate finite non-monetary `Float16` to `±65504.0`.
- **2-Crate `unsafe` Quarantine (`ARCH-02`):** Global `#![forbid(unsafe_code)]` across all safe `app-*` and `tf-*` crates (`Rust 1.100.1` Edition 2024). Only `crates/tf-sys-apple` and `crates/tf-shm` may contain audited `unsafe` blocks, each with mandatory `// SAFETY:` proofs.
- **Zero-Panic Production Code & Free OSS Only:** No `unwrap`, `expect`, `panic`, `todo`, `unimplemented`, `await_holding_lock`, `exit`, or `dbg!` in production code. Zero paid, freemium, BSL, SSPL, or RSAL dependencies (verified by `cargo deny` with `publish = false` on all internal packages).
- **Bi-Temporal Point-in-Time Truth (`C10`, `C13`):** All rule/fee/tax/lot/expiry lookups query C10 bi-temporal `EXCLUDE USING gist` tables (`2021–2026+` corpus, incl. Budget 2026 STT `0.05%` FUT / `0.15%` OPT) via `as_of(eff, know)`. All historical joins use `ASOF JOIN (available_at_ts <= event_ts)` with zero look-ahead leakage.
- **100% Pure Intraday `MIS`, Zero CAS & Top-20 Allocator (`C02`, `C03`, `C16`, `ARCH-14`):** Zero `NRML`/`CNC`/overnight carry entries (`IntradayMisOrder` typestate), zero CAS auction execution, mandatory `08:45 IST` pre-market per-broker risk derivation, Top-20 decreasing-conviction allocation across `Dhan=1` (F&O), `Zerodha=2` (EQ), `Fyers=3` (MCX), `+2%` expiry ELM, zero expiry calendar-spread benefit, and unified broker rate-limit enforcement. `RiskReducing` / `EmergencyFlatten` intents are never blocked by entry throttles.
- **Human Sovereignty, Zero Manual Trade UI & Triple-Wall C17 Isolation (`C17`, `C18`, `ADR-UI-06`):** Every live opening order requires a valid `283 B` OpenBao Ed25519 `TRUEFILL-CERT-V1` certificate (`< 200 ns` verify). Zero manual custom order-entry UI routes or forms (`ARCH-14`). `services/research-worker` (`C17`) is strictly isolated from live broker submission, live OpenBao secrets, and live PG/NATS subjects (`ARCH-04`).
- **Fail-Closed Kill Switch & 20 Chaos Drills (`C19`, `C20`):** Boot halted on ambiguous state, stale `host_session_locks` (`RACE-19`), or stale `LiveBrokerAccountState` (`> 30 s`). `tf-watchdog` enforces `< 5 s` cancel over `384 B` POSIX SHM `/tf_kill_watchdog_v1`. `tf-chaos` is strictly banned from all 9 production binaries (`ARCH-03`); all 20 drills (`D01..D20`) must pass before live capital.
- **Honest Multiple-Testing & Live-Only Tax Purity (`C14`, `C21`):** Trigger-locked monotonic `cumulative_unique_trials_n` feeds DSR (`>= 0.95`); tax tables enforce `CHECK (mode = 'LIVE')`, `CHECK (is_virtual_netting = FALSE)`, and `CHECK (broker_id IN (1,2,3))`.
- **Libraries First, Enforced Pooling & Reversible Migrations:** Shared logic lives in `crates/*`; `services/*` are thin shells that NEVER cross-import. Never construct raw DB, Redis/Valkey, HTTP, NATS, log, or unbounded async clients outside `crates/app-pools`. All schema changes go through reversible SeaORM migrations in `crates/app-migrations` (`m0001..m0006` + TrueFill `m0007..m0024`, 120 domain tables).
- **OpenAPI 3.1, UI Design System & Observability:** Every HTTP route carries `utoipa` annotations (`make contracts`), wraps its Axum router with `app_http::observe_router` + `app_auth::require_auth` + `app_http::shutdown_signal`, exposes `/healthz`, `/readyz`, `/metrics`, and exports OTLP traces when `--profile obs` is enabled. Frontend components live in `ui/src/components/ui` (`shadcn/ui` + AllShadcn) following the 102 approved Paper UI screens (`docs/design/paper/README.md`) with plain-English zero-jargon copy (`ADR-UI-04..06`).
- **No Redundancy:** ALWAYS query CodeGraph (`codegraph query/explore/impact`) or `cargo factory graph` BEFORE creating any new type, helper, crate, or endpoint.
- **Strict PR-Only Governance & Toolchain Pin Sync:** `main` is strictly protected with zero admin bypass (`infra/github/main-ruleset.json` + classic branch protection, squash-only linear history, CodeQL `code_scanning`) and immutable `refs/tags/v*` release tags. Never commit or push directly to `main`; use `cargo factory tx begin <slug> --from-origin` -> `cargo factory tx pr <slug> --title "..."` -> `cargo factory tx gc`. Protected guardrail edits require `allow-guardrail-change` label or repo owner `Guardrail-Change: <reason>` in the PR body. Keep `rust-toolchain.toml` (`1.100.1`), Dockerfiles, and CI pins synchronized.
- **Structured Markdown, Mermaid Diagrams & Mandatory Docs Freshness:** Every documentation file MUST use structured headings (`#` + `##`), valid relative links, and balanced code fences; core docs MUST carry valid Mermaid diagrams (double-quoted node labels for `()`/`[]`). Code/config/schema/infra changes MUST update docs in the same commit (`./scripts/check-docs-freshness.sh`).
- **Engineering Guidelines:** Follow [docs/ENGINEERING_GUIDELINES.md](docs/ENGINEERING_GUIDELINES.md) and [docs/spec/pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md](docs/spec/pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md).

## 2. Enforced 18-Stage Agentic Development Lifecycle
Every non-trivial change MUST progress through:
`intake -> prd/rfc -> analyse -> spec -> research -> formulate -> architect -> structure -> prototype -> design -> refine -> build -> test -> verify -> benchmark -> integrate -> validate -> close (commit & push)`
See [docs/lifecycle/DEVELOPMENT_LIFECYCLE.md](docs/lifecycle/DEVELOPMENT_LIFECYCLE.md) and [docs/lifecycle/AGENTIC_LIFECYCLE.md](docs/lifecycle/AGENTIC_LIFECYCLE.md).

## 3. Beads Project Management & Recursive Task Breakdown
- Use `bd` (Beads, prefix `tf`) for ALL task tracking, logging, blockers, and decisions. Do not maintain markdown TODO lists.
- Decompose work recursively until every leaf task is **atomic and implementable in < 5 minutes** (matching the `370`-Bead plan in [docs/implementation_plan/BEAD_DEPENDENCY_LEDGER.md](docs/implementation_plan/BEAD_DEPENDENCY_LEDGER.md)).
- Every bead MUST carry: `Objective`, `Description`, `Context`, `Priority`, `Dependencies`, `Predecessors`, `Impediments`, `Status`, `Activity Log`, `Decisions`, and `Definition of Done`. Template: [docs/templates/BEAD_TEMPLATE.md](docs/templates/BEAD_TEMPLATE.md).

## 4. Per-Task Quality Gate
Before closing any bead or opening a PR:
1. Run CodeGraph / `cargo factory graph` impact check to confirm zero redundancy.
2. Verify edge cases, fixed-point accuracy, graceful errors, async logging, and latency budgets.
3. Run `./scripts/check-all.sh` (or `make check`) and `cargo factory verify --json`.
4. If HTTP contracts or `.env.example` changed, run `make contracts` and `make env-sync`.
5. Update docs, ADR/RFC/SPEC/CHANGELOG, and `docs/context/PITFALLS_LEDGER.md` for novel fixes.
6. Ship via branch/worktree PR (`cargo factory tx pr`) once approved; never bypass `main` protection.
