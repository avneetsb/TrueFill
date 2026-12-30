# Changelog

All notable changes to **TrueFill** are documented in this file following [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and Semantic Versioning.

## [Unreleased]

### Added (Schema Foundation — `m0007..m0024` & `tf-analytics`)
- **`crates/tf-analytics`:** Scaffolded the 22nd `crates/tf-*` domain crate (`#![forbid(unsafe_code)]`) for C23 historical & live data analytics and 4-stage fail-closed pipeline readiness gates.
- **`crates/app-migrations` (`m0007..m0024`, `120` Domain Tables + `4` SQL Roles):** Added all 18 dependency-ordered, reversible SeaORM 2.0 domain migrations covering `C01..C23 + UI` (`6` bi-temporal `EXCLUDE USING gist` overlap-proof constraints, dynamic monthly range partitions on `oms_orders`/`oms_fills`/`decision_ledger`/`trade_actions`, `pgvector` HNSW `vector(64)` with graceful availability guard, live-only `tax_trade_fills` constraints, monotonic BRIN indexes, `oms_orders` RLS, and least-privilege SQL roles `tf_live_role`, `tf_paper_role`, `tf_autofactory_role`, `tf_tax_role`), verified with `cargo factory check-migrations`, `ARCH-07`, and live PostgreSQL 17 `up -> down -n 18 -> up` round-trip.

### Added (Phase 0 — `tf-p0-f4` Spike `s6`)
- **Spike 6 (`tf-p0-f4-s6`):** Implemented zero-allocation `decode_dhan_full_162_le` (`162 B` LE) and `decode_zerodha_full_184_be` (`184 B` BE) binary WebSocket decoders into `256 B TickL5`, traversal-safe streaming `.spn.zip` XML parser (`zip 9.10.1` + `quick-xml 0.43`), sanitized golden fixtures under `crates/tf-brokers/tests/fixtures/`, and Envoy allowlist `403` enforcement (`decode_p99_us=0.083`, `0` allocs, `60,000` SPAN contracts in `404.1 KiB` peak heap, `403` on unlisted host).

### Fixed (Egress Proxy & Docker Build Hardening)
- **`infra/egress/envoy.yaml`:** Updated `dynamic_forward_proxy_cluster` `@type` URL to `type.googleapis.com/envoy.extensions.clusters.dynamic_forward_proxy.v3.ClusterConfig` so Envoy `v1.40.0` validates and starts healthy.
- **`infra/docker/Dockerfile.rust` & `bins/.gitkeep`:** Added `sharing=locked` on shared Cargo registry/git BuildKit cache mounts (preventing parallel `.cargo-ok` unpack races) and added `COPY bins ./bins` ahead of workspace CLI/watchdog/chaos binaries.

### Added (Phase 0 — `tf-p0-f4` Spikes `s4`, `s5`)
- **Spike 4 (`tf-p0-f4-s4`):** Implemented `tf-lakehouse` Silver `TickL5` Arrow/Parquet writer & read-only DataFusion query helper (`Zstd`, `DELTA_BINARY_PACKED`, dictionary, `instrument_key` Bloom filter); measured `50M` rows compressed to `63.4 MB` (`201.81x` ratio, `1.36 s` write) and `1.57 ms` filtered scan (`result_rows=1`).
- **Spike 5 (`tf-p0-f4-s5`):** Implemented `tf-ml` `16 B` `#[repr(C, align(16))] FlatTreeNode` evaluator (`forust-ml 0.8.1` JSON compiler with `missing_goes_left` NaN parity) and `candle-nn 0.11.1` `CqlQNet` (`64 -> 128 -> 128 -> 6`); measured `30,874` nodes (`482.4 KiB`), `0` allocs, `p99=5.17 µs`, `gbdt_max_diff=1.669e-6 <= 1e-5`, and Metal vs CPU `q_max_diff=0.000e0`, `loss_diff=0.000e0`.

### Added (Phase 0 — `tf-p0-f4` Spikes `s1`, `s2`, `s3`)
- **Spike 1 (`tf-p0-f4-s1`):** Wired full Pillar 4 dependency graph across `crates/tf-*`; upgraded `quick-xml 0.37.5 -> 0.43.0` (`RUSTSEC-2026-0194`/`0195`), dropped unused `datafusion` `"compression"` feature (removing `bzip2-1.0.6`), and scoped `deny.toml` `gemm-f16` ban to `<0.19.0` for `candle-core 0.11.1`. `cargo deny check advisories licenses bans sources` passes cleanly.
- **Spike 2 (`tf-p0-f4-s2`):** Implemented `tf-black76` CPU `f64` reference and `tf-sys-apple` runtime-compiled Metal MSL `df32` Black-76 kernel over `16 KiB` zero-copy `PageAlignedBuffer` (`117.35M` prices/s, `max_rel_err=5.955e-6`).
- **Spike 3 (`tf-p0-f4-s3`):** Implemented `tf-shm` `384 B` `align(128)` `WatchdogShmRegion` (`0600`, `mlock`, `0` `pub unsafe fn`); measured `0.664 ns` `Acquire` read latency and `1.53 ms` `kill -9` child detection.

### Added (Phase 0 — `tf-p0-f3` `ARCH-01..13` Fitness Suite)
- **`crates/arch-tests/tests/` (`tf-p0-f3-t1`..`t4`):** Added all 13 executable architectural fitness tests (`kernel_determinism`, `unsafe_allowlist`, `chaos_prod_ban`, `autofactory_isolation`, `pool_enforcement`, `gateway_contracts`, `migration_safety`, `kernel_constructor`, `float_free_money`, `secret_hygiene`, `metal_precision_boundary`, `supply_chain_gate`, `c22_fleet_boundary`) with `cargo_metadata` graph auditing and negative `syn` fixture tests.

### Added (Phase 0 — `tf-p0-f3` Hybrid Infra & `tf-p0-f2-t9` `tf-screener`)
- **`compose.native.yaml` (`tf-p0-f3-t5`):** Added hybrid Apple Silicon overlay binding stateful infra strictly to `127.0.0.1`, setting PostgreSQL `max_connections=150`, gating `ml-service` behind `profiles: ["linux-ml-only"]`, and enabling `axum` `ws` + `multipart` features in `services/api-gateway`.
- **`infra/egress/envoy.yaml` (`tf-p0-f3-t6`):** Configured exact 15-FQDN SEBI static-IP allowlist (Dhan, Zerodha, Fyers, NSE/BSE/MCX, Telegram/ntfy) with HTTP `CONNECT` support and default-deny `403` catch-all.
- **`infra/ingress/Caddyfile` & `compose.yaml` (`tf-p0-f3-t7`):** Added priority `/oob-kill/trip` (no-store, zero rate limit), `/ws/v1/stream`, `/api/v1/*`, `/webhooks/v1/*` routes pointing to `truefill-api-gateway:3000` and fallback `truefill-ui:8080` backed by explicit Compose network aliases.
- **`infra/openbao/policies/*.hcl` & `Makefile` (`tf-p0-f3-t8`):** Authored 5 least-privilege OpenBao HCL policies (`live`, `paper`, `watchdog`, `autofactory`, `backup`) and appended `host-detect`, `native-build`, `native-up`, `native-down`, `chaos`, `parity`, and `release-gate` targets.
- **`crates/tf-screener`, `crates/tf-compute::host_probe` & `infra/.env.host-auto` (`tf-p0-f2-t9`):** Scaffolded the 21st `crates/tf-*` crate (pure-integer C22 baseline), implemented cross-platform `sysinfo 0.33` host sizing profile generator, committed sanitized non-secret `infra/.env.host-auto`, and allowlisted it in `policy-proxy.sh` / `pr-hygiene.yml` with explicit secret-key rejection.

### Added (Phase 0 — `tf-p0-f2` Core Domain Crates & `tf-core`)
- **20 Base `crates/tf-*` Workspace Skeletons (`tf-p0-f2-t1`):** Registered 18 safe `#![forbid(unsafe_code)]` domain crates and 2 quarantined FFI leaf crates (`tf-sys-apple`, `tf-shm`) with `publish = false` at `# FACTORY_ANCHOR:workspace_members`.
- **`crates/tf-core` Primitives (`tf-p0-f2-t2`..`t8`):** Implemented exact fixed-point `Price`/`Paise` + `i128`/`u128` rounding (`fixed_point.rs`), 6-part `InstrumentId` + BLAKE3 `InstrumentKey(u64)` (`instrument.rs`), `256 B` `align(128)` `TickL5` + `16 B` `DepthLevel` (`market_data.rs`), `BrokerId`/`OrderIntent`/`ClientOrderId` <-> `BrokerTag18` codecs (`broker.rs`, `order.rs`, `codec.rs`), `SecretString` re-export + `SecretStringExt` (`secret.rs`), deterministic `jiff 1.1.1` IST/MCX US-DST `Clock` facade (`time.rs`), and 7-group `proptest` suite (`tests/core_invariants.rs`).

### Added (Phase 0 — `tf-p0-f1` Bootstrap Guards)
- **`deny.toml` (`tf-p0-f1-t5`):** Added explicit `[bans.deny]` guards prohibiting `burn-tch`, `burn-flex`, `gemm-f16`, `ort`, `openssl-sys`, and `pyo3` per Pillar 4 §1.3.
- **`Cargo.toml` & `compose.yaml` (`tf-p0-f1-t1`):** Recorded explicit TrueFill workspace header and canonical `container_name: truefill-api-gateway` matching Pillar 2 naming registry.

## [0.1.0] - 2026-12-29

### Added (TrueFill Foundation, Governance & Complete Specification Baseline)
- **Complete TrueFill Specification & Implementation Suite (`332` files, `106` interlinked Markdown docs):** Ported [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), [docs/DEVELOPMENT_LIFECYCLE.md](docs/DEVELOPMENT_LIFECYCLE.md), [docs/ADR_RFC_INDEX.md](docs/ADR_RFC_INDEX.md) (`93` ADRs, `58` RFCs), all 11 engineering pillars + 5 live-verified Rust/npm library deep-dives (`docs/pillars/`), all 24 component specifications `C01..C23 + UI` + 17 deep sub-specifications (`docs/components/`), the complete 39-doc recursive Beads implementation plan (`370` Beads, `298` atomic `< 5 min` tasks, `6` spikes, `8` human gates, [docs/implementation_plan/BEAD_DEPENDENCY_LEDGER.md](docs/implementation_plan/BEAD_DEPENDENCY_LEDGER.md)), and the bundled **Paper UI Design Book** (`docs/design/paper/`: `102` full-page scrollable screens across `16` pages, `93` semantic tokens, `20` shared components, `122` TSX sources, and `TrueFill_UI_Design_Book.pdf`).
- **Pure-Rust Foundation Monorepo & Runtime Stack (`Rust 1.100.1` / Edition 2024):** Configured 21 foundation `app-*` crates (`app-core`, `app-config`, `app-telemetry`, `app-pools`, `app-secrets`, `app-db`, `app-migrations`, `app-cache`, `app-events`, `app-http`, `app-ml`, `app-jobs`, `app-auth`, `app-storage`, `app-notify`, `app-llm`, `app-io`, `app-audit`, `app-webhooks`, `app-resilience`, `app-testkit`), `arch-tests` (32 executable `syn` AST fitness gates), `xtask` (`cargo factory` + 22-tool stdio MCP server), core containerized services (`api-gateway`, `event-worker`, `ml-service`, `migrator`, `factory-control`), and the React 19 + `shadcn/ui` PWA (`ui/`, `truefill-ui`).
- **TrueFill Project Identity & Demo Cleanup:** Initialized `PROJECT_NAME=truefill`, `GHCR_OWNER=avneetsb`, `GHCR_REPO=truefill`, `.beads/config.yaml` (`issue_prefix: tf`), `.engram/config.json`, `CITATION.cff`, `AUTHORS.md`, `AGENTS.md` + all agent mirrors, `docs/wiki/*`, and operational scripts; removed throwaway `scaffold-demo` cleanly and regenerated OpenAPI 3.1 contracts (`contracts/openapi/`) and TypeScript DTOs (`ui/src/generated/`).
- **Zero-Bypass GitHub Governance & Multi-Arch GHCR Supply Chain:** Configured `avneetsb/TrueFill` with classic `main` branch protection, zero-bypass GitHub Rulesets (`main-strict-pr-only` + `immutable-release-tags`), CodeQL (`Rust`, `JavaScript/TypeScript`, `Actions`), Secret Scanning & Push Protection, blocking Trivy filesystem + container image scans, and native `amd64`/`arm64` GHCR publishing (`ghcr.io/avneetsb/truefill/{api-gateway,event-worker,ml-service,migrator,factory-control,ui,db,tools}`) with SPDX SBOM, SLSA provenance, and keyless Cosign OIDC signatures.
