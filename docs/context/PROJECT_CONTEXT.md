# Living Project Context (Single-Read Agent Orientation)

> Read this file + [DECISION_LEDGER.md](DECISION_LEDGER.md) + [PITFALLS_LEDGER.md](PITFALLS_LEDGER.md) + [STYLE_GUIDE.md](../STYLE_GUIDE.md) at session start before exploring files.
> Authoritative Spec Baseline: `106` `.md` docs · `102` Paper screens · `24` components (`C01..C23 + UI`) · `22` `crates/tf-*` · `21` `app-*` + `arch-tests` + `xtask` (`45` total workspace crates) · `7` `services/*` · `3` `bins/*` · `18` migrations (`m0007..m0024`, `120` unique tables) · `93` ADRs · `58` RFCs · `26` races (`RACE-01..RACE-26`) · `14` `ARCH-*` (`ARCH-01..ARCH-14`) · `20` C20 Chaos Drills (`D01..D20`) · `370` total beads (`298` atomic `< 5 min` tasks) · `~15 GB/yr` live / `~29 GB` 5-yr bootstrap / `<= 45 GB` cap on `256 GB` SSD · Top-20 conviction intraday MIS per broker (`Dhan=1`, `Zerodha=2`, `Fyers=3`).

## TrueFill Domain Crates (`crates/tf-*` — 22 Crates)

| Crate | Layer | Responsibility & Safety Boundary | Key Exports / Modules |
|-------|-------|----------------------------------|-----------------------|
| `tf-core` | Layer 0 | Zero-I/O domain primitives (`#![forbid(unsafe_code)]`) | `Price(i64)`, `Paise(i64)`, `InstrumentId`, `InstrumentKey(u64)`, `TickL5` (`256 B`, `align(128)`), `BrokerId`, `Provenance`, `OrderIntent`, `codec`, `time` (`jiff 1.1.1`) |
| `tf-black76` | Layer 0 | Pure Black-76 option pricing math (`#![forbid(unsafe_code)]`) | `pricing`, `greeks`, `iv_solver` (Newton-Raphson + Brent), `svi`, `gex` |
| `tf-rules` | Layer 1 | Bi-temporal market calendar, rules, 2021–2026+ corpus & CAS windows (`#![forbid(unsafe_code)]`) | `bitemporal`, `calendar`, `amo`, `fees`, `tax_rules`, `corporate_actions`, `radar`, `snapshot` (`Arc<RulesSnapshot>`), `auto_updater` (`18` sources) |
| `tf-lakehouse` | Layer 1 | Medallion Bronze/Silver/Gold Arrow+Parquet+DataFusion (`#![forbid(unsafe_code)]`) | `bronze`, `silver`, `gold`, `bars`, `dq` (`DQ-01..07`), `asof_pit`, `datafusion`, `snapshot_hash`, `connectors`, `backup` |
| `tf-compute` | Layer 1 | Hardware abstraction & `host_probe` scaling (`#![forbid(unsafe_code)]`) | `backend`, `host_probe`, `metal`, `amx`, `cpu_simd`, `spsc` (`SpscRing128`), `qos`, `memory_pressure`, `parity` |
| `tf-brokers` | Layer 1 | 3 segment-locked broker adapters + 4 WS lanes (`#![forbid(unsafe_code)]`) | `traits`, `auth` (OpenBao TOTP), `l5_agg`, `reconciler`, `ws_proxy`, `adapters::{dhan,zerodha,fyers}` |
| `tf-rms` | Layer 2 | Indian RMS, SPAN 16-scenario, Budget 2026 STT & expiry ELM (`#![forbid(unsafe_code)]`) | `span`, `collateral`, `stress`, `delivery_ramp`, `charges` (`i128 -> Paise`), `premarket_risk` |
| `tf-oms` | Layer 2 | 11-state OMS FSM, MPP collars, Disaster SL-L, OTR guard & L5 sim (`#![forbid(unsafe_code)]`) | `fsm`, `smart`, `split`, `basket` (Hedge-First), `stp_netting`, `l5_sim`, `calibration` |
| `tf-constraints` | Layer 2 | User risk constraints, Top-20 MIS allocator policy & anti-tilt (`#![forbid(unsafe_code)]`) | `policy`, `table` (`EffectivePolicyTable`), `anti_tilt`, `dry_run`, `mis_allocator` |
| `tf-governance` | Layer 2 | C18 lifecycle/certs + C19 kill-switch/flatten (`#![forbid(unsafe_code)]`) | `lifecycle`, `cert` (`283 B TRUEFILL-CERT-V1`), `cusum`, `dossier`, `kill_latch`, `flatten` |
| `tf-strategy` | Layer 2 | Shared causal features, typed `StrategyIr` & gauntlet (`#![forbid(unsafe_code)]`) | `features`, `ir`, `payoff`, `evolution`, `gauntlet` (CPCV/WFO/DSR/PBO) |
| `tf-ml` | Layer 2 | Meta-labeling GBDT, drift monitor & safe Offline RL (`#![forbid(unsafe_code)]`) | `gbdt_fast`, `clamp`, `drift` (PSI/Brier), `triple_barrier`, `cql` (`CQL`/`IQL` + DR-OPE) |
| `tf-position` | Layer 2 | House-Money pyramiding, scale-out & rolls (`#![forbid(unsafe_code)]`) | `spec`, `state`, `pyramid`, `scale_out`, `options_roll`, `hedge` |
| `tf-regime` | Layer 2 | Causal HMM, BOCPD shock bypass & allocator (`#![forbid(unsafe_code)]`) | `taxonomy`, `hmm_forward`, `bocpd`, `hysteresis`, `affinity`, `allocator` |
| `tf-ledger` | Layer 2 | C08 decision ledger + C14 search registry (`#![forbid(unsafe_code)]`) | `waterfall`, `counterfactual`, `rl_pack`, `similarity` (`vector(64)`), `postmortem`, `registry` |
| `tf-tax` | Layer 2 | Indian ITR, cross-broker FIFO & CA pack (`#![forbid(unsafe_code)]`) | `types` (`LiveFillOnly`), `fifo`, `grandfather_112a`, `icai_turnover`, `sec44ab`, `advance_tax`, `ca_pack` |
| `tf-screener` | Layer 2 | Autonomous Top-20 conviction intraday MIS screener (`#![forbid(unsafe_code)]`) | `scorer`, `tiers`, `budget`, `selector`, `host_lock` |
| `tf-analytics` | Layer 2 | Zero-copy Parquet analytics & 4-stage readiness gate (`#![forbid(unsafe_code)]`) | `scanner`, `coverage`, `gaps`, `option_chain`, `feed_quality`, `readiness`, `storage_health`, `export` |
| `tf-kernel` | Layer 3 | Single-threaded deterministic 10-stage kernel (`#![forbid(unsafe_code)]`) | `step`, `rng` (`ChaCha8`), `wal` (`TFWL` CRC32C), `replay`, `state_hash` (`blake3`) |
| `tf-chaos` | Test-Only | Loopback chaos harness (`D01..D20`, banned from prod binaries) | `mock_broker`, `loopback_guard`, `fault_script`, `drills`, `wal_bundle` |
| `tf-sys-apple` | FFI Leaf | **Quarantined `unsafe` #1:** Apple Silicon Metal/AMX/QoS/16 KiB pages | `PageAlignedBuffer`, `MetalDevice`, `MetalPipeline`, `AmxBlas`, `QosPin`, `MemoryPressureWatcher` |
| `tf-shm` | FFI Leaf | **Quarantined `unsafe` #2:** POSIX SHM `/tf_kill_watchdog_v1` (`384 B`) | `ShmKillLatch` (`read_bitmap`, `trip_bit`, `write_heartbeat`, `read_heartbeat`) |

## Inherited Scaffold & Tooling Crates (21 `app-*` + `arch-tests` + `xtask`)

| Crate | Responsibility | Key Exports / Ports |
|-------|---------------|---------------------|
| `app-core` | Zero-I/O domain primitives | `AppError`, `AppResult`, `SecretString`, `RequestContext`, `PageRequest`, `HealthCheck` |
| `app-config` | Validated layered config | `AppConfig` + `infra/.env.host-auto` (`TF_HOST_PROFILE`) |
| `app-telemetry` | Async logs + OTel tracing + metrics | `init`, `LogPoolGuard`, `build_prometheus_builder`, OTLP -> Tempo |
| `app-pools` | **Sole pool constructor (`ARCH-05`)** | `DbPool`, `RedisPool`, `HttpClientPool` (`no_proxy` + `SsrfSafeResolver`), `QueuePool`, `AsyncTaskPool`, `WritePool<T>` |
| `app-secrets` | OpenBao KVv2 & Transit Ed25519 secrets | `SecretProvider`, `OpenBaoClient`, `InMemorySecretProvider` |
| `app-db` | SeaORM entities & transactional helpers | `TelemetryRow`, `insert_telemetry_batch`, `format_vector_literal`, `ExportTable` |
| `app-migrations` | Governed SeaORM 2.0 migrations | Scaffold `m0001..m0006` + TrueFill `m0007..m0024` (`18` migrations, `120` unique tables) |
| `app-cache` | Pooled Valkey 8.1 cache | `CacheStore`, `PooledRedisCache`, `InMemoryCache`, `get_or_load_json`, `jittered_ttl` |
| `app-events` | NATS JetStream 2.15 event bus | `EventPublisher`, `JetStreamPublisher`, `EventEnvelope`, `subjects::dead_letter` |
| `app-http` | Shared HTTP + auto observability + shutdown | `ApiError`, `observe_router`, `shutdown_signal`, `bootstrap_service_config`, `render_metrics` |
| `app-ml` | Pure-Rust scaffold ML adapter | `Embedder`, `ModelRegistry`, `cosine_similarity` (`ndarray 0.17`) |
| `app-jobs` | Extended C11 durable job/DAG/cron engine | `CheckpointCursor` (8 variants), `fenced_lease`, `cron_dsl`, `dag`, `lanes`, `touch_lease` |
| `app-auth` | Single-owner auth + RFC 6238 TOTP | `AuthProvider`, `SingleOwnerAuth`, `require_auth_with_revocation` |
| `app-storage` | Local-volume blob storage (`path.ancestors()` guarded) | `BlobStore`, `LocalFsBlobStore`, `InMemoryBlobStore` |
| `app-notify` | Extended C12 alerting & redaction engine | `RedactedText`, `SecretScrubber` (8 classes), `p0_direct`, `failover`, `telegram_2way` |
| `app-llm` | Hexagonal local/optional LLM port | `LlmClient`, `OllamaLlmClient`, `ResilientLlmClient` |
| `app-io` | Portable tabular import/export | `TabularFormat`, `encode_csv`, `decode_csv`, `export_records`, `import_records` |
| `app-audit` | Immutable append-only audit & trash bin | `AuditStore`, `SeaOrmAuditStore`, `InMemoryAuditStore`, `AuditEntry` |
| `app-webhooks` | HMAC-SHA256 webhook connectors | `sign_webhook_payload`, `verify_webhook_signature`, `PooledWebhookDispatcher` |
| `app-resilience` | Rate limit, breaker & idempotency | `RateLimiter`, `CircuitBreaker` (`CircuitProbeGuard`), `check_or_store_idempotency` |
| `app-testkit` | Shared test fixtures & fakes | `test_config`, `test_ml_registry`, re-exported fakes |
| `arch-tests` | Executable `syn` AST fitness suite | **32 scaffold tests + 14 TrueFill `ARCH-01..ARCH-14` invariants** |
| `xtask` (`factory`) | Deterministic Software Factory CLI & MCP | `anchors`, `compiler`, `spec`, `verify`, `context`, `graph`, `patch`, `tx`, `mcp`, `check-migrations` |

## Services (`services/*` — 7 Services) & Standalone Binaries (`bins/*` — 3 Binaries)

- `services/api-gateway` (`tf-api-gateway`, Docker `:3000`) — OpenAPI 3.1 REST, `150 ms` conflated WS proxy (`/ws/v1/market-data`), `/oob-kill/trip` proxy, C10/C16/C18/C21/C22/C23/UI APIs, `--dump-openapi`, TOTP overrides.
- `services/event-worker` (`tf-event-worker`, Docker `:9092`) — C11 Lanes 1–2 (`07:30 IST` + hourly 18-source rules circular watcher, `08:45:00 IST` `sys.premarket_risk_derive`, `15:05/15:00/22:55 IST` hard auto-flat jobs, `16:45 IST` C22 screener, EOD compaction, `02:00 IST` `rclone crypt`, Sunday restore drill), C08, C10, C12, C13, C21.
- `services/ml-service` (`tf-ml-service`, native `com.truefill.ml-service` / Docker `:3001`) — C05 GBDT/CQL/IQL training & shadow inference, C06 Student-t HMM fitting (`E-core + Metal/AMX` on macOS, `CpuSimdBackend` on Linux).
- `services/migrator` (`tf-migrator`, Docker one-shot) — Runs reversible SeaORM 2.0 migrations `m0001..m0024` (`120` unique tables + `4` SQL roles).
- `services/market-ingestor` (`tf-market-ingestor`, native `com.truefill.market-ingestor`) — C01 3-broker (`Dhan=1`, `Zerodha=2`, `Fyers=3`) 4-lane WS aggregator, Black-76 backfill, C13 Core NATS fan-out (`< 1 ms`) + Bronze `.bin.zst` writer.
- `services/trading-engine` (`tf-trading-engine`, native `com.truefill.trading-engine`) — C09 single-threaded deterministic kernel (Live & Paper shards), `TFWL` WAL, `4×` `128 B` SPSC rings, in-process `tf-ml` GBDT, C19 SHM heartbeat writer.
- `services/research-worker` (`tf-research-worker`, native `com.truefill.research-worker`) — C11 Lane 3 compute (`QOS_CLASS_UTILITY = 0x11`): C04 discovery, C02 sweeps, C14 dedup, C17 AutoFactory (triple-wall `ARCH-04` live-broker/cert isolated).
- `bins/tf-watchdog` (native `com.truefill.watchdog`) — Standalone C19 OS dead-man binary (`3 s` timeout on `/tf_kill_watchdog_v1`), `127.0.0.1:9199/oob-kill/trip`, direct emergency `CANCEL_ALL`.
- `bins/tf-cli` (alias `truefill`) — `host detect`, `portable export/import`, `archive migrate-off-gdrive`, `kill --scope global --mode flatten`, `replay bisect`, cert/CA verification.
- `bins/tf-chaos-runner` (CI/test only, excluded from prod) — Executes all `20` C20 Chaos Drills (`D01..D20`) against loopback mocks.
- `ui` (`truefill-ui`, Docker `:8080` unprivileged `alpine:3.23` nginx behind `truefill-ingress`) — React 19 + Vite + Tailwind v4 + `shadcn/ui` + PWA v2 (`102` approved Paper screens, zero browser trading math, zero manual custom trade bypass).
- `services/factory-control` (`:3099`, opt-in `--profile studio`, disabled in production) — Inherited scaffold Factory Studio control plane (Doctor checklist, Blueprint Gallery, AI Spec Drafter, Time Machine).
<!-- FACTORY_ANCHOR:context_services -->

## Infrastructure Containers & Host Storage / Allocation Envelope

- **Lean default (`15` core+obs containers):** `truefill-ingress` (Caddy `2.11.9-alpine`) · `truefill-egress` (Envoy `v1.40.0` static IP `:3128`) · `truefill-db` (PostgreSQL 17 + `pgvector` + `pg_duckdb` + `btree_gist`) · `truefill-redis` (Valkey `8.1-alpine`) · `truefill-nats` (JetStream `2.15-alpine`) · `truefill-openbao` (`2.7.4` KVv2 + Transit Ed25519) · `truefill-api-gateway` · `truefill-event-worker` · `truefill-migrator` · `truefill-ui` · `truefill-ml-service` (Linux CI/VPS) · `truefill-prometheus` · `truefill-grafana` · `truefill-tempo` · `truefill-alertmanager` (+ optional `--profile llm` `truefill-ollama`).
- **Storage Envelope (`256 GB` SSD baseline):** `~15.0 GB/yr` live capture (`20` Zerodha EQ MIS `~3.2 GB/yr` + `4` Dhan Index Chains `~7.0 GB/yr` + `16` Dhan Stock F&O `~2.4 GB/yr` + `12` Fyers MCX `~2.4 GB/yr`, `~42–60 MB/trading day`, zero CAS/overnight ticks stored) + `~14.0 GB` 2021–2024 cold 1m OHLCV/Bhavcopy/EOD OI (`~3.5 GB/yr × 4`, on-the-fly Black-76 L5 = `0 GB`) = **`~29 GB` 5-yr bootstrap** (`<= 45 GB` local active cap; `< 25 MB` 5-yr rules corpus; `< 120 MB/yr` permanent PG metadata; virtualized Gold features = `0 GB` permanent).
- **Broker Allocation Model:** Top-20 conviction intraday MIS per broker (`Dhan=1` NFO/BFO F&O, `Zerodha=2` NSE/BSE EQ, `Fyers=3` MCX COM; `<= 52` active live symbols total; zero AngelOne/Upstox active). Pre-market risk derivation runs at `08:45:00 IST`; hard auto-flat triggers at `15:05/15:00/22:55 IST` (mandatory flat `15:10/15:05/23:00 IST`).
- **Related Indexes:** [ARCHITECTURE.md](../ARCHITECTURE.md) · [ADR_RFC_INDEX.md](../adr/ADR_RFC_INDEX.md) · [BEAD_DEPENDENCY_LEDGER.md](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md) · [DATABASE_AND_SCHEMA_DESIGN.md](../spec/pillars/DATABASE_AND_SCHEMA_DESIGN.md) · [NAMING_AND_TOPOLOGY_REGISTRY.md](../spec/pillars/NAMING_AND_TOPOLOGY_REGISTRY.md)
- **Documentation Layout:** top-level guides in `docs/*.md`; component specs in [`docs/spec/components/`](../spec/README.md), recursive sub-specs in `docs/spec/subspecs/`, pillars + library deep-dives in `docs/spec/pillars/`; ADRs in [`docs/adr/`](../adr/README.md) (`ADR-0001..0120`, original IDs such as `ADR-C19-01` preserved in each record), RFCs in [`docs/rfc/`](../rfc/README.md) (`RFC-0001..0065`); lifecycles in `docs/lifecycle/` ([DEVELOPMENT_LIFECYCLE.md](../lifecycle/DEVELOPMENT_LIFECYCLE.md)).

## Trade Journal & Decision Ledger Update (2027-01-02)

- `services/event-worker/src/ledger/`: durable `LedgerPgRepository` wiring, bounded `seen_keys`, `learning_brief_dag.rs`, DLQ routing for malformed `tf.ledger.events`.
- `services/api-gateway/src/routes/{ledger,journal,search_and_webhooks}.rs`: RBAC `ReadPortfolio` enforcement, financial column immutability (`403`), unknown field rejection (`400`), CSV formula-injection defense-in-depth, BlobStore export downloads, global search integration.
- `ui/src/components/journal/`: modular 19-screen Paper implementation (`JournalKpiStrip`, `JournalCalendarHeatmap`, `JournalPeriodViews`, `JournalGroupViews`, `JournalLeaksAndReconcile`, `JournalModelAndRlViews`, `JournalSkippedAndReplay`, `JournalOverlays`, `JournalStatesGallery`, `JournalResponsiveViews`, `WaterfallChart`, `SimilarSetupsPanel`).
