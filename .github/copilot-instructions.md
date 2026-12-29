# GitHub Copilot Instructions — TrueFill

Canonical policy: [../AGENTS.md](../AGENTS.md).

## Core TrueFill Engineering Rules
- **Pure Rust (`1.100.1` Edition 2024), Zero Panics, 100% Free OSS:** No `unwrap()`, `expect()`, or `panic!()` in production code; return typed `Result` / `AppError`. Global `#![forbid(unsafe_code)]` outside audited FFI leaves `crates/tf-sys-apple` and `crates/tf-shm` (`ARCH-02`).
- **TrueFill Domain Invariants:** Single deterministic `C09` `step()` kernel (`ARCH-01`, `BTreeMap` only); fixed-point `Price(i64)` (`1e-4` INR) and `Paise(i64)` (`1e-2` INR) with `i128` intermediates; bi-temporal `C10`/`C13` PIT truth; 100% pure intraday `MIS` + zero CAS + Top-20 decreasing-conviction allocator (`Dhan=1`, `Zerodha=2`, `Fyers=3`); `283 B` Ed25519 `TRUEFILL-CERT-V1`; zero manual custom trade UI (`ADR-UI-06`, `ARCH-14`); `tf-chaos` banned from prod (`ARCH-03`).
- **Enforced Pooling & Migrations:** Never construct raw DB, Redis/Valkey, HTTP, or NATS clients outside `crates/app-pools`. Schema changes go strictly through reversible SeaORM migrations in `crates/app-migrations` (`m0001..m0024`).
- **HTTP, Auth & OpenAPI 3.1:** Every HTTP service wraps its Axum router with `app_http::observe_router`, enforces `app_auth::require_auth` on `/api/*`, wires `app_http::shutdown_signal`, and exports OpenAPI 3.1 (`make contracts`).
- **UI (`ui/`):** React 19 + TypeScript strict + `shadcn/ui` matching the 102 Paper screens (`docs/design/paper/README.md`) using `ui/src/lib/api.ts` (never raw `fetch()` in components) and plain-English zero-jargon copy (`ADR-UI-04..06`).
- **Strict PR-Only `main` & Docs Freshness:** Never push directly to `main`; use `cargo factory tx begin <slug> --from-origin` -> `cargo factory tx pr`. Update docs in the same commit (`./scripts/check-docs-freshness.sh --staged`) and verify with `./scripts/check-all.sh` and `cargo factory verify --json`. Guardrail edits require `Guardrail-Change: <reason>` or `allow-guardrail-change`.
