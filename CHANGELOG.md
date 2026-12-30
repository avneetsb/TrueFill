# Changelog

All notable changes to **TrueFill** are documented in this file following [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and Semantic Versioning.

## [Unreleased]

### Added (Phase 0 — `tf-p0-f1` Bootstrap Guards)
- **`deny.toml` (`tf-p0-f1-t5`):** Added explicit `[bans.deny]` guards prohibiting `burn-tch`, `burn-flex`, `gemm-f16`, `ort`, `openssl-sys`, and `pyo3` per Pillar 4 §1.3.
- **`Cargo.toml` & `compose.yaml` (`tf-p0-f1-t1`):** Recorded explicit TrueFill workspace header and canonical `container_name: truefill-api-gateway` matching Pillar 2 naming registry.

## [0.1.0] - 2026-12-29

### Added (TrueFill Foundation, Governance & Complete Specification Baseline)
- **Complete TrueFill Specification & Implementation Suite (`332` files, `106` interlinked Markdown docs):** Ported [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), [docs/DEVELOPMENT_LIFECYCLE.md](docs/DEVELOPMENT_LIFECYCLE.md), [docs/ADR_RFC_INDEX.md](docs/ADR_RFC_INDEX.md) (`93` ADRs, `58` RFCs), all 11 engineering pillars + 5 live-verified Rust/npm library deep-dives (`docs/pillars/`), all 24 component specifications `C01..C23 + UI` + 17 deep sub-specifications (`docs/components/`), the complete 39-doc recursive Beads implementation plan (`370` Beads, `298` atomic `< 5 min` tasks, `6` spikes, `8` human gates, [docs/implementation_plan/BEAD_DEPENDENCY_LEDGER.md](docs/implementation_plan/BEAD_DEPENDENCY_LEDGER.md)), and the bundled **Paper UI Design Book** (`docs/design/paper/`: `102` full-page scrollable screens across `16` pages, `93` semantic tokens, `20` shared components, `122` TSX sources, and `TrueFill_UI_Design_Book.pdf`).
- **Pure-Rust Foundation Monorepo & Runtime Stack (`Rust 1.100.1` / Edition 2024):** Configured 21 foundation `app-*` crates (`app-core`, `app-config`, `app-telemetry`, `app-pools`, `app-secrets`, `app-db`, `app-migrations`, `app-cache`, `app-events`, `app-http`, `app-ml`, `app-jobs`, `app-auth`, `app-storage`, `app-notify`, `app-llm`, `app-io`, `app-audit`, `app-webhooks`, `app-resilience`, `app-testkit`), `arch-tests` (32 executable `syn` AST fitness gates), `xtask` (`cargo factory` + 22-tool stdio MCP server), core containerized services (`api-gateway`, `event-worker`, `ml-service`, `migrator`, `factory-control`), and the React 19 + `shadcn/ui` PWA (`ui/`, `truefill-ui`).
- **TrueFill Project Identity & Demo Cleanup:** Initialized `PROJECT_NAME=truefill`, `GHCR_OWNER=avneetsb`, `GHCR_REPO=truefill`, `.beads/config.yaml` (`issue_prefix: tf`), `.engram/config.json`, `CITATION.cff`, `AUTHORS.md`, `AGENTS.md` + all agent mirrors, `docs/wiki/*`, and operational scripts; removed throwaway `scaffold-demo` cleanly and regenerated OpenAPI 3.1 contracts (`contracts/openapi/`) and TypeScript DTOs (`ui/src/generated/`).
- **Zero-Bypass GitHub Governance & Multi-Arch GHCR Supply Chain:** Configured `avneetsb/TrueFill` with classic `main` branch protection, zero-bypass GitHub Rulesets (`main-strict-pr-only` + `immutable-release-tags`), CodeQL (`Rust`, `JavaScript/TypeScript`, `Actions`), Secret Scanning & Push Protection, blocking Trivy filesystem + container image scans, and native `amd64`/`arm64` GHCR publishing (`ghcr.io/avneetsb/truefill/{api-gateway,event-worker,ml-service,migrator,factory-control,ui,db,tools}`) with SPDX SBOM, SLSA provenance, and keyless Cosign OIDC signatures.
