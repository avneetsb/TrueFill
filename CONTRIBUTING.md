# Contributing to TrueFill

Thank you for contributing to **TrueFill**, an autonomous pure-Rust algorithmic trading, quantitative research, Indian RMS/SPAN risk, and Indian ITR tax platform for NSE, BSE, NFO, BFO, and MCX.

## Before You Start

1. Read [AGENTS.md](AGENTS.md), [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), [docs/context/PROJECT_CONTEXT.md](docs/context/PROJECT_CONTEXT.md), [docs/context/PITFALLS_LEDGER.md](docs/context/PITFALLS_LEDGER.md), and [docs/lifecycle/DEVELOPMENT_LIFECYCLE.md](docs/lifecycle/DEVELOPMENT_LIFECYCLE.md).
2. Run `make install-hooks` so `.githooks/pre-commit` and `.githooks/pre-push` protect `main` and enforce documentation freshness locally.
3. Claim or create an atomic `< 5 min` task in Beads (`bd`) following [docs/templates/BEAD_TEMPLATE.md](docs/templates/BEAD_TEMPLATE.md) and [docs/implementation_plan/BEAD_DEPENDENCY_LEDGER.md](docs/implementation_plan/BEAD_DEPENDENCY_LEDGER.md), and query CodeGraph (`make codegraph-status`) before implementing to eliminate duplication.

## Pull Request & Auto-Merge Policy

`main` is strictly protected by both GitHub Rulesets (`main-strict-pr-only`, zero admin bypass) and classic branch protection, requiring linear squash-only history, CodeQL scanning, and three status checks (`CI Gate`, `Dependency, Secret & Posture Audit`, `PR Hygiene & Guardrail Check`).

1. **Branch from latest `origin/main`:** Use `cargo factory tx begin <slug> --from-origin` (or `git checkout -b feat/<bead>-<slug> origin/main`).
2. **Use Conventional Commits:** PR titles must follow `feat(scope): ...`, `fix(scope): ...`, `docs: ...`, `chore: ...`, etc.
3. **Auto-Merge Rules (`.github/workflows/pr-automerge.yml`):**
   - Declarative policy lives in `infra/github/automerge-policy.json`.
   - Non-draft PRs authored by the repo owner carrying the **`auto-merge`** label (or non-major `dependabot[bot]` PRs) automatically enable **squash auto-merge with branch deletion**.
   - Blocking labels (`do-not-merge`, `hold`, `wip`) or draft status immediately disable auto-merge.
   - Fork PRs never auto-merge and require explicit maintainer review.
4. **Protected Guardrail Paths:** Modifying `deny.toml`, `clippy.toml`, `rust-toolchain.toml`, `scripts/check-*.sh`, `scripts/policy-proxy.sh`, `.githooks/*`, `crates/arch-tests/*`, `crates/xtask/src/{verify,migrations_lint,main,tx}.rs`, `crates/xtask/Cargo.toml`, `.github/workflows/*`, or `infra/github/*` requires `allow-guardrail-change` label or repo owner `Guardrail-Change: <reason>` in the PR body.

## TrueFill Architecture & Safety Invariants

- **Pure Rust & Free OSS Only (`deny.toml`):** Rust `1.100.1` Edition 2024; zero paid/BSL/SSPL/RSAL dependencies; zero `unwrap()`/`expect()`/`panic!()` in production code.
- **2-Crate `unsafe` Quarantine (`ARCH-02`):** Global `#![forbid(unsafe_code)]` across all safe `app-*` and `tf-*` crates; `unsafe` is permitted solely inside audited leaves `crates/tf-sys-apple` and `crates/tf-shm` with mandatory `// SAFETY:` proofs.
- **Exact Money & Determinism (`C09`):** Fixed-point `Price(i64)` (`1e-4` INR) and `Paise(i64)` (`1e-2` INR) with `i128` intermediates; `BTreeMap`-only deterministic kernel state; zero ambient clocks/RNG/I/O in deterministic crates (`ARCH-01`).
- **Pure Intraday `MIS` & Zero Manual Trade UI (`ADR-C03-05`, `ADR-UI-06`, `ARCH-14`):** No `NRML`/`CNC`/overnight carry entries, zero CAS auction execution, and zero manual custom order-entry UI controls.
- **Enforced Connection Pooling (`crates/app-pools`) & Reversible Migrations (`crates/app-migrations`):** Never construct raw DB/Redis/HTTP/NATS clients outside `app-pools`; all schema changes go through reversible SeaORM migrations (`m0001..m0024`).
- **Documentation & Contract Parity:** Run `make check` and `make contracts` (`contracts/openapi/` + `ui/src/generated/`) before opening a PR; update relevant docs and ledgers in the same commit.
