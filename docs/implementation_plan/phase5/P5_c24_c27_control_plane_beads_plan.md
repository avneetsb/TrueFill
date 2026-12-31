# Phase 5 Control Plane Beads Plan (`tf-p5`: C27, C25, C24, C26 & Harmonization)

## 1. Epic & Feature Breakdown (60 Beads: 1 Epic + 5 Features + 54 Atomic Task Leaves)
All 60 beads are tracked durably in `.beads/dolt/` (`bd list --status open`):
- **`tf-p5-f1` (13 tasks: `tf-p5-f1-t01..t13`)**: C27 Global Auth, Sessions & Zero-Trust Perimeter (`m0028`, pure-Rust crypto `chacha20poly1305`+`p256`, `SessionStore` `RACE-30`, Argon2id/TOTP `ADR-C27-02`, WebAuthn ES256/EdDSA, Lockout Governor, Scoped Read-Only API Keys, Caddy `forward_auth`, Gateway `zero_trust`, `ARCH-15`, `tf-cli auth`, React screens, `c27_perimeter_e2e`).
- **`tf-p5-f2` (11 tasks: `tf-p5-f2-t01..t11`)**: C25 OpenBao Secret Vault Control Center (`m0026`, `vault-admin.hcl`, `OpenBaoAdminClient`, 5-domain write-only catalog, `ARCH-04` policy auditor & `RACE-28` lock, `TFVS01` USB Raft snapshot codec `RACE-32`, 16 Vault REST + WS routes, nightly `event-worker` jobs, `tf-cli vault`, React screens, `c25_vault_e2e`).
- **`tf-p5-f3` (11 tasks: `tf-p5-f3-t01..t11`)**: C24 Broker Integration Hub (`m0025`, `broker-hub-writer.hcl`, `BrokerDescriptor` catalog, write-only onboarding, 300s PKCE OAuth + CAPTCHA fallback `RACE-27`, 8-point read-only probe + dual-source SEBI static IP verifier, 15 Broker REST + WS routes, `market-ingestor` `ArcSwap` hot-reload, `tf-cli brokers`, React screens, `c24_broker_hub_e2e`).
- **`tf-p5-f4` (11 tasks: `tf-p5-f4-t01..t11`)**: C26 Unified Observability, Live Logs & System Monitor (`m0027`, `<= 1.28 GB` Prometheus/Tempo caps + `observability_storage_caps` test, `ScrubbedNatsLogLayer` `RACE-29`, Zstd-19 log archiver, allowlisted `PromQueryId` proxy + Valkey fallback, Tempo waterfall + P0 non-silenceable proxy, dual-scrubbed `<= 10 MiB` support bundle, 14 Monitor REST + `150 ms` WS routes, `tf-cli monitor`, React screens, `c26_monitor_e2e`).
- **`tf-p5-f5` (8 tasks: `tf-p5-f5-t01..t08`)**: Cross-Component Harmonization, 187-Screen Paper Exports, C23 Readiness Integration, Global Search + Inbound Webhook Log, Responsive Core Layouts, `m0007..m0028` 136-Table Roundtrip (`< 8.5 MB/yr`), Cross-Component Playwright E2E across `1440px`/`768px`/`390px`, and Full Workspace `ARCH-01..15` Release Gate.

## 2. Execution Batches
- **PR #36 (Phase 5A):** `tf-p5-f5-t01` + `tf-p5-f1-t01..t13` (C27) + `tf-p5-f2-t01..t11` (C25) — 25 leaves.
- **PR #37 (Phase 5B):** `tf-p5-f3-t01..t11` (C24) + `tf-p5-f4-t01..t11` (C26) + `tf-p5-f5-t02..t08` — 29 leaves.

## 3. References
- [Bead Dependency Ledger](../BEAD_DEPENDENCY_LEDGER.md)
- [C24–C27 Harmonized Pack](../../components/C24_C27_harmonized_architecture_storage_and_ecosystem_pack.md)
