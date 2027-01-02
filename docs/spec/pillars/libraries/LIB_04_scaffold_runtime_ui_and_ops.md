# Library Deep Guide 04 — `rust-app-scaffold v1.2.3` Crates, Web Runtime, React 19 UI & Containers

[Home](../../../README.md) | [Scaffold Guide](../SCAFFOLD_INTEGRATION_GUIDE.md) | [Naming & Topology](../NAMING_AND_TOPOLOGY_REGISTRY.md) | [Database & Schema](../DATABASE_AND_SCHEMA_DESIGN.md) | [API & Contracts](../API_DESIGN_AND_CONTRACTS.md) | [Solo Ops Runbook](../SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md) | [Implementation Plan](../../../implementation_plan/README.md) | [Bead Ledger](../../../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)

> **Authoritative Scope:** `97` total `.md` docs (incl. `design/paper/README.md`) · `64` Paper screens (`16` pages, `13` UI views, `93` semantic tokens, `20` shared components) · `24` components (`C01..C23 + UI`) · `15` sub-specs (`SUB-C22`, `SUB-C23`, `SUB-C01-LANES-STORAGE-V2`, `SUB-C02-C05-C17-EXEC-RL`) · `3` segment-locked live brokers (`Dhan = 1` F&O, `Zerodha = 2` Cash EQ, `Fyers = 3` MCX COM; `Sim = 255`) · `22` workspace `crates/tf-*` (`20` safe + `2` unsafe; single shared pure-Rust feature pipeline in `crates/tf-strategy/src/features.rs`) · `17` migrations (`m0007..m0023`, `112` unique tables) · `87` ADRs · `54` RFCs · `24` races (`RACE-01..RACE-24`) · `13` `ARCH-*` · `18` C20 Chaos Drills (`D01..D18`) · `~14 GB/yr` Ultra-Lean Storage v2 (`ADR-C13-06`, reduced from `~20 GB/yr`) · `347` total beads (`278` atomic `< 5 min` tasks, `49` features, `6` epics, `6` spikes, `8` human gates).

> **Grounded Baseline:** Every symbol name, crate version, UI package, container image tag, and port below is pinned verbatim to the directly inspected **`rust-app-scaffold v1.2.3`** commit **`6a22eaa`**. Zero uninspected symbol names appear in the export table.

---

## 1. Architecture Overview & Reuse Policy

TrueFill builds directly on `rust-app-scaffold v1.2.3` (`6a22eaa`) so platform plumbing stays inside `crates/app-*` while trading domain logic stays inside `crates/tf-*`. No trading type enters `app-*`, and no `tf-*` crate re-implements auth, config hydration, Prometheus rendering, caching, job locking, audit logging, or webhook signing.

```mermaid
flowchart TB
  subgraph L0["Layer 0: Core Contracts & Config"]
    CORE["app_core\nAppResult | AppError | SecretString\nPageRequest | HealthCheck"]
    CFG["app_config\nAppConfig"]
    SEC["app_secrets\nSecretProvider | OpenBaoClient\nhydrate_config_secrets"]
  end

  subgraph L1["Layer 1: Pools, Transport & Observability"]
    POOLS["app_pools\nDbPool | RedisPool | HttpClientPool\nQueuePool | AsyncTaskPool | WritePool"]
    TEL["app_telemetry\ninit | build_prometheus_builder\nLogPoolGuard | record_event"]
    HTTP["app_http\nbootstrap_service_config | observe_router\nApiError | render_metrics | shutdown_signal"]
    RES["app_resilience\nRateLimiter | CircuitBreaker\nclaim_idempotency | complete_idempotency"]
    AUTH["app_auth\nSingleOwnerAuth | require_auth\nhash_password | SESSION_COOKIE_NAME"]
  end

  subgraph L2["Layer 2: Data, Messaging, Jobs & Edge"]
    DB["app_db + app_migrations\nItemRepository | insert_telemetry_batch\nm0001..m0006 + FACTORY_ANCHOR"]
    CACHE["app_cache\nCacheStore | PooledRedisCache\nSingleFlightGroup | jittered_ttl"]
    EVT["app_events + app_jobs\nEventEnvelope | JetStreamPublisher\nJobEngine | SeaOrmJobStore"]
    OPS["app_audit | app_notify | app_webhooks\napp_storage | app_io | app_llm | app_ml"]
  end

  subgraph L3["Layer 3: TrueFill Consumers & Testkit"]
    TF["crates/tf-* + services/*\nre-export pub use app_core::SecretString"]
    TK["app_testkit\nInMemoryCache | RecordingPublisher\nRecordingNotifier | test_config"]
  end

  CORE --> CFG & SEC & POOLS & RES
  CFG --> HTTP & TEL
  SEC --> HTTP
  POOLS --> DB & CACHE & EVT & OPS
  TEL --> HTTP
  RES --> HTTP
  AUTH --> HTTP
  HTTP & DB & CACHE & EVT & OPS --> TF
  TF -.->|"unit & integration tests"| TK

  classDef core fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef infra fill:#e0f2fe,stroke:#0369a1,stroke-width:1.5px,color:#0c4a6e
  classDef data fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef ops fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef tf fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef test fill:#ffe4e6,stroke:#be123c,stroke-width:1.5px,color:#881337

  class CORE,CFG,SEC core
  class POOLS,TEL,HTTP,RES,AUTH infra
  class DB,CACHE,EVT data
  class OPS ops
  class TF tf
  class TK test
```

### 1.1 Three Integration Rules

1. **Import Verbatim Exports:** Reference `app_*` types directly; only `tf-core` re-exports `pub use app_core::SecretString;` so zero domain crate leaks raw secret strings.
2. **Isolate Hot-Path Work:** C09 `tf-kernel` stays pure (`zero I/O`). `app_pools`, `app_db`, `app_cache`, `app_events`, and `app_http` execute strictly in service layers (`api-gateway`, `event-worker`, `ml-service`, `market-ingestor`, `trading-engine` async boundary, `research-worker`).
3. **Never Modify Scaffold Anchors Outside Markers:** Insert TrueFill workspace members and `m0007`–`m0023` migrations only at `FACTORY_ANCHOR` markers.

---

## 2. Complete 21-Crate `crates/app-*` Verbatim Symbol Reuse Table

Every symbol below is copied verbatim from inspected `rust-app-scaffold v1.2.3` (`6a22eaa`) exports.

| # | Crate | Exact Inspected Exports (`6a22eaa`) | TrueFill Consumer(s) | Exact Usage Contract & Guardrail |
|---|---|---|---|---|
| 1 | `app_core` | `AppResult<T>`, `AppError`, `SecretString`, `RequestContext`, `PageRequest`, `PageResponse<T>`, `HealthCheck`, `validate_non_empty` | All services; `tf-core` | `tf-core` re-exports `pub use app_core::SecretString;`. Keep zero trading types inside `app_core`. |
| 2 | `app_config` | `AppConfig` | All 9 prod binaries | Layered config struct hydrated from TOML, env, and OpenBao before server bind. |
| 3 | `app_http` | `RequestCorrelationId`, `hydrate_and_validate_config`, `bootstrap_service_config`, `ErrorBody`, `ApiError`, `status_for_error`, `HealthStatus`, `DependencyStatus`, `render_metrics(handle: &PrometheusHandle) -> impl IntoResponse + use<>`, `DEFAULT_MAX_BODY_BYTES = 2 * 1024 * 1024`, `DEFAULT_SERVER_TIMEOUT_SECS = 30`, `shutdown_signal`, `observe_router`, `observe_router_with_timeout` | `api-gateway`, `ml-service`, worker health servers | Standard startup (`bootstrap_service_config`), `2 MiB` body cap, `30 s` default timeout, `/metrics` via `render_metrics`, `SIGINT`/`SIGTERM` via `shutdown_signal`. Bypass timeout/rate limit on `/oob-kill/trip`. |
| 4 | `app_resilience` | `RateLimiter` (`DEFAULT_RATE_LIMITER_MAX_ENTRIES = 10_000`), `BreakerState`, `CircuitBreaker`, `CircuitProbeGuard`, `IdempotencyClaim`, `claim_idempotency`, `complete_idempotency`, `check_or_store_idempotency` | `api-gateway`, `tf-brokers`, `event-worker` | Reuse directly for in-process rate limiting, broker circuit breaking, and mutation idempotency. Evaluated Axum `0.8` alternative for distributed Valkey-backed rate limits: `tower_governor = "0.8.0"` + `governor = "0.10.0"`. |
| 5 | `app_cache` | `MAX_CACHE_VALUE_BYTES = 1024 * 1024`, `DEFAULT_REDIS_CMD_TIMEOUT = 5s`, `validate_cache_write`, `jittered_ttl`, `CacheStore`, `get_json`, `set_json`, `SingleFlightGroup` (`MAX_SINGLE_FLIGHT_LOCKS = 1024`), `single_flight_get_or_load_json`, `get_or_load_json`, `PooledRedisCache`, `InMemoryCache` | `api-gateway`, `event-worker`, `tf-rules`, `tf-ledger` | Enforce `<= 1 MiB` value size and `5 s` Redis command timeout. Use `SingleFlightGroup` to prevent cache stampedes on option-chain snapshots and C10 rules loads. |
| 6 | `app_pools` | `DbPool`, `RedisPool`, `HttpClientPool`, `validate_external_url_with_proxy`, `validate_external_url`, `QueuePool`, `AsyncTaskPool`, `WritePool<T>` | All services, `tf-brokers`, `tf-lakehouse` | Pass `EGRESS_PROXY_URL` (`http://egress:3128`) into `HttpClientPool` + `validate_external_url_with_proxy` so outbound HTTP stays inside Envoy's static-IP allowlist. Use `WritePool<T>` for batched telemetry/ledger flushes. |
| 7 | `app_db` | `ItemRepository`, `insert_telemetry_batch`, `format_vector_literal(&[f32])`, `ExportTable` | `event-worker`, `api-gateway`, `tf-ledger` | Use `format_vector_literal(&[f32])` for C08 `vector(64)` pgvector HNSW queries and `insert_telemetry_batch` for high-throughput row writes. Use `ExportTable` only on non-partitioned tables; partitioned parents require `COPY (SELECT ...)`. |
| 8 | `app_migrations` | `Migrator::migrations()`, `m0001_create_items` .. `m0006_create_audit_logs`, `// FACTORY_ANCHOR:migration_mods`, `// FACTORY_ANCHOR:migration_list` | `migrator` (`tf-migrator`) | Append TrueFill's 17 reversible migrations (`m0007`–`m0023`, `112` unique tables) strictly inside the two factory anchors. Keep `m0001`–`m0006` unmodified. |
| 9 | `app_events` | `EventEnvelope<T>`, `EventPublisher`, `publish_event`, `JetStreamPublisher`, `RecordingPublisher` | `market-ingestor`, `trading-engine`, `event-worker`, `research-worker` | Wrap every NATS JetStream payload in `EventEnvelope<T>`. Use `RecordingPublisher` in deterministic unit tests. |
| 10 | `app_jobs` | `BUILTIN_SYSTEM_JOB_KINDS`, `JobHandler`, `JobStore`, `JobRegistry`, `JobEngine`, `SeaOrmJobStore`, `InMemoryJobStore` | `event-worker`, `research-worker` (C11) | Extend with TrueFill lanes (`Lane 0..3`), fenced `lease_token`, and DAG checkpoints on top of `JobEngine` + `SeaOrmJobStore`. |
| 11 | `app_secrets` | `SecretProvider`, `OpenBaoClient`, `check_openbao_health`, `InMemorySecretProvider`, `hydrate_config_secrets` | All prod services, `tf-watchdog` | Call `hydrate_config_secrets` during `bootstrap_service_config`. Probe Vault readiness with `check_openbao_health`. |
| 12 | `app_auth` | `SESSION_COOKIE_NAME`, `hash_password`, `token_fingerprint`, `revoked_session_cache_key`, `SingleOwnerAuth`, `require_auth` | `api-gateway` | Protect every operator route with `require_auth` + `SingleOwnerAuth`. Store only Argon2id hashes (`hash_password`) and session digests (`token_fingerprint`). Exempt `/oob-kill/trip` from TOTP. |
| 13 | `app_telemetry` | `DEFAULT_DURATION_BUCKETS`, `LogPoolGuard`, `init`, `build_prometheus_builder`, `record_event` | All 9 prod binaries | Hold `LogPoolGuard` in `main()` until exit so buffered logs flush cleanly. Build Prometheus recorder with `build_prometheus_builder` using `DEFAULT_DURATION_BUCKETS`. |
| 14 | `app_notify` | `NotifySeverity`, `Notification`, `Notifier`, `NtfyNotifier`, `WebhookNotifier`, `CompositeNotifier`, `RecordingNotifier`, `build_notifier` | `event-worker`, `tf-watchdog` (C12) | Route P0 alerts through `CompositeNotifier` (`NtfyNotifier` + Telegram `WebhookNotifier`). Swap in `RecordingNotifier` inside test harnesses. |
| 15 | `app_webhooks` | `sign_webhook_payload`, `verify_webhook_signature`, `WebhookDeliveryConfig`, `WebhookDispatcher`, `PooledWebhookDispatcher`, `is_retryable_webhook_status` | `api-gateway`, `event-worker` | Verify inbound TradingView/Chartink HMAC signatures via `verify_webhook_signature`; send outbound webhooks via `PooledWebhookDispatcher` honoring `is_retryable_webhook_status`. |
| 16 | `app_storage` | `BlobStore`, `LocalFsBlobStore` (`path.ancestors()` traversal check built in), `InMemoryBlobStore` | `tf-lakehouse`, `event-worker`, `api-gateway` | Store local CA export archives, WAL snapshots, and artifacts via `LocalFsBlobStore` with built-in `path.ancestors()` path-traversal protection. |
| 17 | `app_llm` | `LlmClient`, `OllamaLlmClient`, `ResilientLlmClient`, `build_llm_client` | `research-worker`, `event-worker` | Optional `$0` local Ollama integration wrapped in `ResilientLlmClient`. Never place on the live C09 order path. |
| 18 | `app_io` | `TabularFormat`, `encode_csv`, `decode_csv`, `encode_ndjson`, `decode_ndjson`, `export_records`, `import_records` | `tf-tax` (C21), `tf-rules` (C10), `api-gateway` | Encode CSV/NDJSON files inside C21's 8-file CA export ZIP and C10 bhavcopy/circular imports with typed errors. |
| 19 | `app_audit` | `AuditEntry`, `NewAuditEntry`, `AuditStore`, `SeaOrmAuditStore`, `InMemoryAuditStore` | `api-gateway`, `event-worker`, `tf-governance` | Persist every TOTP gate, kill-switch event, policy edit, broker session rotation, and `make restore-drill` pass/fail result as an immutable `AuditEntry`. |
| 20 | `app_ml` | `Embedder`, `DeterministicHashEmbedder`, `ModelRegistry`, `cosine_similarity`, `TensorLinearEmbedder` | `ml-service`, `tf-ledger` (C08) | Use `DeterministicHashEmbedder` for zero-external-dep CI similarity tests, `ModelRegistry` for versioned artifacts, and `cosine_similarity` alongside pgvector checks. |
| 21 | `app_testkit` | `InMemoryCache`, `RecordingPublisher`, `RecordingNotifier`, `CircuitBreaker`, `RateLimiter`, `InMemorySecretProvider`, `InMemoryBlobStore`, `test_config`, `test_ml_registry` | All `#[cfg(test)]` & `tests/` suites | Single import for deterministic unit tests without starting Postgres, Valkey, NATS, or OpenBao. |

### 2.1 High-Value Reuse Caveats

- **`app_http::observe_router` vs `observe_router_with_timeout`:** Use `observe_router_with_timeout` on `/api/v1/tax/fy/{fy_label}/export-pack` or heavy DataFusion queries only with an explicit per-route ceiling; never wrap `/ws/v1/stream` or `/oob-kill/trip` in a `30 s` response timeout.
- **`app_resilience` vs `tower_governor`:** In-process `RateLimiter` (`DEFAULT_RATE_LIMITER_MAX_ENTRIES = 10_000`) handles single-node TrueFill cleanly. If you later run multiple `api-gateway` replicas sharing rate budgets, pair `tower_governor = "0.8.0"` + `governor = "0.10.0"` with Valkey backing.
- **`app_cache::MAX_CACHE_VALUE_BYTES`:** Option chains with > `1 MiB` serialized JSON exceed `validate_cache_write`. Split chains per `(underlying, expiry)` key rather than raising the global `1 MiB` cap.
- **`app_pools::validate_external_url_with_proxy`:** Always invoke before dialing any broker or exchange URL loaded from config or DB so SSRF attempts fail closed before touching sockets.

---

## 3. Web Runtime & Backend Dependency Notes (`services/api-gateway`)

### 3.1 Required Crate Feature Delta in `services/api-gateway/Cargo.toml`

The root `Cargo.toml` enables only `axum` features `["json", "macros"]`. `services/api-gateway/Cargo.toml` must explicitly add `"ws"` (for `/ws/v1/stream` conflated frames) and `"multipart"` (for CSV contract-note uploads in C21 and legacy opening-lot imports):

```toml
[dependencies]
axum = { workspace = true, features = ["ws", "multipart"] }
utoipa = { workspace = true }          # 6.0 — OpenAPI 3.1 schema derivation + --dump-openapi
sea-orm = { workspace = true }         # 2.0 — PostgreSQL 17 + pgvector queries
async-nats = { workspace = true }      # 0.53 — Core + JetStream subscriptions
deadpool-redis = { workspace = true }  # 0.23 — Valkey RESP3 pooled client
tower-http = { workspace = true }      # 0.6 — trace, compression, CORS, request-id layers
```

### 3.2 Exact Backend Runtime Stack Matrix

| Crate | Pinned Version | Role in `api-gateway` / Services | Operational Constraint |
|---|---|---|---|
| `axum` | `0.8` (`workspace = true`) | HTTP router, extractors, WS upgrades, multipart uploads | Root enables `["json", "macros"]`; `api-gateway` adds `["ws", "multipart"]`. |
| `utoipa` | `6.0` | OpenAPI 3.1 spec generation via `--dump-openapi` | Feeds `openapi-typescript 7.6.1` -> `openapi-fetch 0.17.0` with zero manual DTO drift. |
| `sea-orm` | `2.0` | Async ORM & query builder over `app_pools::DbPool` | Paired with `sea-orm-migration 2.0` for reversible `m0007`–`m0023` (`112` unique tables). |
| `async-nats` | `0.53` | Dual-plane NATS Core (`tf.ticks.l5.*`) + JetStream | Wrap events in `app_events::EventEnvelope<T>`; ACL-isolate C17 from live order subjects. |
| `deadpool-redis` | `0.23` | Pooled RESP3 client for Valkey `8.1` | Enforce `DEFAULT_REDIS_CMD_TIMEOUT = 5s` via `app_cache::PooledRedisCache`. |
| `tower-http` | `0.6` | Security headers, gzip/br, body limits, tracing | Enforce `DEFAULT_MAX_BODY_BYTES = 2 * 1024 * 1024` except multipart upload route with explicit cap. |
| `tower_governor` + `governor` | `0.8.0` + `0.10.0` (evaluated) | Optional distributed Axum `0.8` rate limiter | Not enabled by default; `app_resilience::RateLimiter` suffices for solo single-node mode. |

### 3.3 Startup, Health & Shutdown Sequence

1. `app_http::bootstrap_service_config()` loads `AppConfig`, calls `app_secrets::hydrate_config_secrets`, validates all required fields, and initializes `app_telemetry::init` (returning `LogPoolGuard`).
2. Construct `DbPool`, `RedisPool`, `HttpClientPool` (with `EGRESS_PROXY_URL`), `JetStreamPublisher`, `SingleOwnerAuth`, `CircuitBreaker`, `RateLimiter`, and `SeaOrmAuditStore`.
3. Build two routers:
   - **Normal Router:** Protected by `app_auth::require_auth` and wrapped with `app_http::observe_router` (or `observe_router_with_timeout`).
   - **Isolated OOB Router:** Serves `/oob-kill/trip` on a non-rate-limited path forwarding directly to `tf-watchdog` (`127.0.0.1:9199/oob-kill/trip`) with zero TOTP and zero DB pool wait.
4. Bind `/healthz` (`HealthStatus`), `/readyz` (`DependencyStatus` + `check_openbao_health`), and `/metrics` (`render_metrics(&prom_handle)`).
5. Call `axum::serve(...).with_graceful_shutdown(app_http::shutdown_signal())` so `SIGINT` and `SIGTERM` drain in-flight requests before dropping `LogPoolGuard`.

---

## 4. React 19 UI Library Lifecycles & Safety Rules (`ui/`)

### 4.1 Complete Package Matrix (Scaffold-Bundled + 4 Added OSS Packages)

| Package | Version | License | Origin | Exact Role & Lifecycle Contract |
|---|---|---|---|---|
| `react` | `19.0.0` | `MIT` | Scaffold | Component runtime, `useTransition` for filter changes, ErrorBoundary around `SafetyHeader`. |
| `vite` | `6.1.0` | `MIT` | Scaffold | Dev server + static production build output served by `truefill-ui` (`nginx:8080`). |
| `tailwindcss` | `4.0.6` | `MIT` | Scaffold | Utility CSS engine; compile-time zero-runtime styles. |
| `@radix-ui/*` | Scaffold pin | `MIT` | Scaffold | Accessible dialogs, drawers, tabs, popovers (TOTP re-arm modal, FY lock confirm). |
| `lucide-react` | `0.577.0` | `ISC` | Scaffold | Monoline icons for status badges, alerts, and kill-switch header. |
| `openapi-typescript` | `7.6.1` | `MIT` | Scaffold | Build-time codegen from `api-gateway --dump-openapi` into `ui/src/api/schema.d.ts`. |
| `vitest` | `5.1.2` | `MIT` | Scaffold | Unit & component test runner verifying WS reconnect, chart cleanup, and SW rules. |
| `openapi-fetch` | `0.17.0` | `MIT` | **TrueFill Add** | Zero-overhead typed HTTP client bound to `paths` from `openapi-typescript`; attaches `X-Idempotency-Key` and CSRF token headers. |
| `lightweight-charts` | `5.4.0` | `Apache-2.0` | **TrueFill Add** | High-FPS canvas charts for NIFTY/stock candles, equity curves, and drawdown overlays. **Strict cleanup on unmount required.** |
| `@tanstack/react-virtual` | `3.15.4` | `MIT` | **TrueFill Add** | Row virtualization for 200+ strike option chains and 10,000+ row C08 decision blotters (`<= 40` mounted DOM rows). |
| `vite-plugin-pwa` | `2.0.0` | `MIT` | **TrueFill Add** | Generates service worker for instant static shell caching while forcing **`NetworkOnly`** on `/api/*`, `/ws/*`, and `/oob-kill/*`. |

### 4.2 Type-Safe API, Chart Canvas, Virtualizer & PWA Lifecycle Diagram

```mermaid
flowchart LR
  subgraph GEN["Build-Time Contract"]
    OA["api-gateway --dump-openapi\n(utoipa 6.0)"] --> OTS["openapi-typescript 7.6.1\nschema.d.ts"]
  end

  subgraph UI["React 19 Browser Runtime"]
    OF["openapi-fetch 0.17.0\nTyped REST + CSRF +\nX-Idempotency-Key"]
    WS["150 ms Conflated WS\n/ws/v1/stream\nAuto-reconnect + Backoff"]
    LC["lightweight-charts 5.4.0\ncreateChart() on mount\nchart.remove() on unmount"]
    RV["@tanstack/react-virtual 3.15.4\nOption Chain & Blotter\noverscan=8 (~35 DOM rows)"]
    SH["SafetyHeader ErrorBoundary\nRaw-HTML /oob-kill/trip\nFallback Button"]
  end

  subgraph SW["vite-plugin-pwa 2.0.0 Service Worker"]
    CACHE["CacheFirst: Static JS/CSS/Fonts"]
    NET["NetworkOnly (NO CACHE):\n/api/* | /ws/* | /oob-kill/*"]
  end

  OTS --> OF
  OF --> NET
  WS --> NET
  SH --> NET
  WS --> LC & RV
  OF --> LC & RV
  CACHE --> UI

  classDef build fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef data fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef viz fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef safe fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef sw fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef cache fill:#e0f2fe,stroke:#0369a1,stroke-width:1.5px,color:#0c4a6e

  class OA,OTS build
  class OF,WS data
  class LC,RV viz
  class SH safe
  class NET sw
  class CACHE cache
```

### 4.3 Mandatory Lifecycle Snippets & Failure Prevention

1. **`lightweight-charts 5.4.0` Canvas Cleanup (prevents GPU memory leaks on tab switch):**
   - Create chart + series inside `useEffect`, observe container size via `ResizeObserver`, and **always** call `resizeObserver.disconnect()` and `chart.remove()` inside the cleanup function.
   - Store incoming `150 ms` WebSocket ticks in a `ref` and call `series.update(bar)` directly — never trigger a full React state re-render per tick.
2. **`@tanstack/react-virtual 3.15.4` Virtualization:**
   - Pin fixed row heights (`estimateSize: () => 28`) on the option chain (`CE | Strike | PE`) and C08 decision blotter so scroll layout never thrashes during expiry-day OI bursts.
   - Pass stable keys (`instrument_key` or `decision_id`) to `getItemKey` so open expandable detail rows remain anchored while live prices stream.
3. **`vite-plugin-pwa 2.0.0` Zero-Stale-Trading Rule:**
   - Register Workbox `runtimeCaching` rules with `handler: "NetworkOnly"` for `/api/*`, `/ws/*`, and `/oob-kill/*`, and explicitly exclude those prefixes from `navigateFallbackDenylist` (`[/^\/api\//, /^\/ws\//, /^\/oob-kill\//]`).
   - Stale cached trading positions, margin numbers, or blocked kill-switch POSTs are banned.
4. **`openapi-fetch 0.17.0` Contract Gate:**
   - CI runs `api-gateway --dump-openapi > openapi.json && npx openapi-typescript openapi.json -o ui/src/api/schema.d.ts` and fails if `git diff --exit-code ui/src/api/schema.d.ts` reports drift.

### 4.4 Exact `vite-plugin-pwa` & `lightweight-charts` Reference Patterns

```ts
// ui/vite.config.ts — strict NetworkOnly exclusions for trading routes
VitePWA({
  registerType: "autoUpdate",
  workbox: {
    navigateFallbackDenylist: [/^\/api\//, /^\/ws\//, /^\/oob-kill\//],
    runtimeCaching: [
      { urlPattern: /^\/api\//, handler: "NetworkOnly" },
      { urlPattern: /^\/ws\//, handler: "NetworkOnly" },
      { urlPattern: /^\/oob-kill\//, handler: "NetworkOnly" },
    ],
  },
});
```

```ts
// Chart mount/unmount lifecycle (lightweight-charts 5.4.0)
useEffect(() => {
  const el = containerRef.current;
  if (!el) return;
  const chart = createChart(el, { autoSize: false, width: el.clientWidth, height: 320 });
  const series = chart.addSeries(CandlestickSeries);
  const ro = new ResizeObserver(([entry]) => {
    chart.applyOptions({ width: Math.floor(entry.contentRect.width) });
  });
  ro.observe(el);
  return () => {
    ro.disconnect();
    chart.remove(); // mandatory GPU canvas cleanup
  };
}, []);
```

---

## 5. Exact `rust-app-scaffold v1.2.3` (`6a22eaa`) Container & Port Topology

### 5.1 Container Topology Diagram (`6a22eaa` Baseline)

```mermaid
flowchart TB
  OP["Solo Operator\nTailscale HTTPS"] -->|"host :8080 / :8443"| ING["truefill-ingress\ncaddy:2.11.9-alpine\n:80 / :443\n# FACTORY_ANCHOR:caddy_routes"]

  ING -->|"static SPA"| UI["truefill-ui\nalpine:3.23 + patched\nunprivileged nginx:8080\nui/nginx.conf | /tmp/*"]
  ING -->|"/api/* /ws/* /oob-kill/*"| API["truefill-api-gateway\n:3000\naxum ws+multipart"]

  API --> ML["truefill-ml-service\n:3001"]
  API --> OB["truefill-openbao\nghcr.io/openbao/openbao:2.7.4\n:8200 (IPC_LOCK)"]
  API -->|"EGRESS_PROXY_URL=http://egress:3128"| EG["truefill-egress\nenvoyproxy/envoy:v1.40.0\nproxy :3128 | admin :9901 /dev/tcp"]
  EG -->|"Static-IP Allowlist\n(unlisted -> 403)"| EXT["Brokers | NSE/BSE/MCX\nTelegram | ntfy"]

  subgraph OBS["Observability Plane (6a22eaa Exact Pins)"]
    TP["grafana/tempo:2.7.2\nready :3200 | OTLP :4318"]
    PM["prom/prometheus:v3.17.0\n:9090"]
    AM["prom/alertmanager:v0.35.1\n:9093"]
    GF["grafana/grafana-oss:11.5.2\n:3000"]
  end

  API -.->|"OTLP/HTTP :4318"| TP
  PM -.->|"scrape /metrics"| API & ML & EG
  PM --> AM
  GF --> PM & TP

  classDef ext fill:#e0f2fe,stroke:#0369a1,stroke-width:1.5px,color:#0c4a6e
  classDef edge fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef app fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef sec fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef obs fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef egress fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a

  class OP,EXT ext
  class ING,UI edge
  class API,ML app
  class OB sec
  class TP,PM,AM,GF obs
  class EG egress
```

### 5.2 Complete `6a22eaa` Image, Port & Healthcheck Table

| Container Service | Exact Image / Base (`6a22eaa`) | Container Port(s) | Host Port / Route | Healthcheck & Hardening Detail |
|---|---|---|---|---|
| `truefill-ui` | `alpine:3.23` + patched unprivileged `nginx` | `:8080` | Behind `truefill-ingress` | Serves built Vite bundle via `ui/nginx.conf`. Writes PID, client-body, proxy, and fastcgi temp dirs strictly to `/tmp/*` for `read_only: true` root FS. |
| `truefill-ingress` | `caddy:2.11.9-alpine` | `:80`, `:443` | Host `:8080`, `:8443` | Custom routes anchored at `# FACTORY_ANCHOR:caddy_routes` inside Caddyfile. Terminates TLS and proxies `/oob-kill/trip` with zero rate limit. |
| `truefill-api-gateway` | Rust `1.100-*` builder -> slim runtime | `:3000` | Behind `truefill-ingress` | Exposes `/healthz`, `/readyz`, `/metrics`, `--dump-openapi`. Adds `axum` `ws` + `multipart` features. |
| `truefill-ml-service` | Rust `1.100-*` builder -> slim runtime | `:3001` | Internal DNS (or host override on macOS) | Serves bounded shadow inference and model registry control endpoints. |
| `truefill-egress` | `envoyproxy/envoy:v1.40.0` | `:3128` (proxy), `:9901` (admin) | Internal `EGRESS_PROXY_URL=http://egress:3128` | Healthcheck runs bash `/dev/tcp/127.0.0.1/9901` (`GET /ready`) with zero `curl` binary. Unlisted domains return HTTP `403`. |
| `truefill-tempo` | `grafana/tempo:2.7.2` | `:3200` (query/ready), `:4318` (OTLP HTTP) | Internal DNS | Readiness probe: `GET :3200/ready`. Receives OTLP spans from `app_telemetry::init`. |
| `truefill-prometheus` | `prom/prometheus:v3.17.0` | `:9090` | Internal DNS | Scrapes `/metrics` rendered by `app_http::render_metrics`. Evaluates alert rules. |
| `truefill-alertmanager` | `prom/alertmanager:v0.35.1` | `:9093` | Internal DNS | Dispatches alert groups to C12 notification webhooks and `NtfyNotifier`. |
| `truefill-grafana` | `grafana/grafana-oss:11.5.2` | `:3000` | Internal DNS (proxied path) | Note: shares container port `:3000` with `truefill-api-gateway` in separate container namespaces — assign distinct host ports if publishing locally. |
| `truefill-openbao` | `ghcr.io/openbao/openbao:2.7.4` | `:8200` | Internal DNS / `127.0.0.1:8200` | Requires `cap_add: [IPC_LOCK]`. **Never** set `disable_mlock = true`. Probed by `app_secrets::check_openbao_health`. |

### 5.3 Exact `ui/nginx.conf` (`/tmp/*`) & `# FACTORY_ANCHOR:caddy_routes` Contracts

`truefill-ui` runs unprivileged patched `nginx` inside `alpine:3.23` on `:8080` under a `read_only: true` root filesystem. Every writable path points to `/tmp/*` (backed by a small `tmpfs` mount):

```nginx
pid /tmp/nginx.pid;
http {
  client_body_temp_path /tmp/client_body;
  proxy_temp_path       /tmp/proxy_temp;
  fastcgi_temp_path     /tmp/fastcgi_temp;
  uwsgi_temp_path       /tmp/uwsgi_temp;
  scgi_temp_path        /tmp/scgi_temp;
  server {
    listen 8080;
    root /usr/share/nginx/html;
    location / { try_files $uri /index.html; }
  }
}
```

In `truefill-ingress` (`caddy:2.11.9-alpine`, container `:80/:443`, host `8080/8443`), TrueFill routes sit strictly inside `# FACTORY_ANCHOR:caddy_routes`:

```caddyfile
# FACTORY_ANCHOR:caddy_routes
handle /oob-kill/* {
  reverse_proxy api-gateway:3000 { flush_interval -1 }
}
handle /ws/* {
  reverse_proxy api-gateway:3000 { flush_interval -1 }
}
handle /api/* {
  reverse_proxy api-gateway:3000
}
handle {
  reverse_proxy ui:8080
}
```

### 5.4 Reconciliation Note: Upstream `6a22eaa` vs Earlier TrueFill Drafts

Earlier TrueFill docs ([Naming & Topology](../NAMING_AND_TOPOLOGY_REGISTRY.md) and [Scaffold Integration Guide](../SCAFFOLD_INTEGRATION_GUIDE.md)) drafted custom port overrides before inspecting `6a22eaa` line-by-line. Apply this exact reconciliation table when implementing `compose.yaml` and `compose.native.yaml` (Phase 0):

| Service / Setting | Verbatim `6a22eaa` Baseline (This Doc) | Earlier Draft Override in Pillar 2 / 3 | Implementation Action |
|---|---|---|---|
| `truefill-ui` server | `alpine:3.23` + unprivileged **`nginx:8080`** (`ui/nginx.conf`, `/tmp/*`) | Caddy static SPA `:3000` | Keep `6a22eaa` unprivileged `nginx:8080`; update `Caddyfile` upstream to `truefill-ui:8080`. |
| `truefill-api-gateway` port | `:3000` | `:8080` | Keep `6a22eaa` `:3000`; point `# FACTORY_ANCHOR:caddy_routes` to `truefill-api-gateway:3000`. |
| `truefill-ml-service` port | `:3001` | `:3002` | Keep `6a22eaa` `:3001` in Compose (set `127.0.0.1:3001` in `compose.native.yaml` macOS overlay). |
| `truefill-egress` proxy port | `:3128` (`EGRESS_PROXY_URL=http://egress:3128`) | `:10000` | Keep `6a22eaa` `:3128` (admin remains `:9901` probed via `/dev/tcp`). |
| `truefill-tempo` ready/query port | `:3200/ready` (OTLP `:4318`) | `:3100` (OTLP `:4318`) | Keep `6a22eaa` `:3200` for Grafana datasource and readiness probe. |
| `truefill-grafana` container port | `:3000` | `:3001` | Keep container port `:3000`; map host loopback as `127.0.0.1:3003:3000` if exposed locally. |

---

### 5.5 Auto-Detected Single-Host Compose Env (`infra/.env.host-auto`) & Pluggable `rclone crypt` Offsite Remotes
TrueFill generates a single auto-detected **`infra/.env.host-auto`** file via `crates/tf-compute::host_probe` / `tf-cli host detect` (also `POST /api/v1/host/detect`) passed with `docker compose -f compose.yaml -f compose.native.yaml --env-file infra/.env.host-auto` so any single host operates cleanly with zero static per-RAM-tier overlay files (`Docker RAM = clamp(round(total_ram_gb * 0.22), 3 GB, 16 GB)`, `TF_LOCAL_AI_ENGINE_MODE = external_host_openai` preferring host-native **Splash**/**oMLX** per `ADR-C15-05` with legacy `TF_OLLAMA_ENABLED` fallback) and zero peer-to-peer LAN/Tailscale cluster assumptions:

| Example `infra/.env.host-auto` Output | Auto-Detected Host RAM | Computed `Docker RAM` & Ollama Flag | Key Storage, Metal & Runtime Behavior |
|---|---|---|---|
| **Low-RAM example (`24 GB`)** | `<= 24 GB` RAM host (e.g. `256 GB` free SSD -> **`<= 112 GB`** for `8+` yrs @ `~14 GB/yr`, reduced from `~20 GB/yr`) | **`5 GB`** (`clamp(round(24 × 0.22), 3, 16)`), `TF_LOCAL_AI_ENGINE_MODE=auto` (`oMLX` `9B-4bit` optional / `off`) | Compact PG `shared_buffers`, trimmed Valkey cache, `7d` local Bronze (`3 × 112 KiB` dicts), `7 GiB` C14 memo (`90d` losing-trial TTL), `90d` PG cold Parquet offload (`< 2.5 GB` active PG; `< 120 MB/yr` permanent PG incl. `C21` tax `< 50 MB/yr`). Fanless laptops add `70%` thermal duty + AC-only Lane 3 guard. |
| **High-RAM example (`128 GB`)** | `>= 64 GB` RAM host (e.g. `512 GB` free SSD -> **`16+` full yrs** @ `~14 GB/yr`) | **`16 GB`** (`clamp(round(128 × 0.22), 3, 16)`), `TF_LOCAL_AI_ENGINE_MODE=auto` (`Splash`/`oMLX` `Qwen3.6-35B-A3B-6bit`) | Full `shared_buffers`, `30d` local Bronze (`3 × 112 KiB` dicts), `16 GiB` C14 memo (`90d` losing-trial TTL), `90d` PG cold Parquet offload, `256–512 MiB` Metal tiles (`50%` VRAM cap). |

*(Arbitrary unknown Linux cloud VMs auto-cap local disk at **`floor(usable_free_disk_gb * 0.65)`** with `faer 0.21.6` CPU SIMD.)*

All encrypted offsite backups, `pg_dump` snapshots, offline portable switch bundles (`tf-cli portable export/import`), and `CompactL5Codec` v2 + `ADR-C13-06` (`~14 GB/yr`, reduced from `~20 GB/yr`; `~112 GB` for 8 yrs) lakehouse mirrors run through **pluggable `rclone crypt` remotes** with zero vendor lock-in and zero peer networking:

### 5.6 CI Safety-Crate Mutation Testing (`cargo-mutants`)
CI executes `cargo-mutants` (`MIT`, dev-only tool) scoped strictly to the 5 safety-critical domain crates (`tf-oms`, `tf-rms`, `tf-governance`, `tf-constraints`, `tf-tax`) via `--in-diff` on pull requests and a weekly full sweep requiring **`>= 85%` mutation kill score** (zero surviving mutants on `Disaster SL-L` cancel-before-exit `RACE-21`, `OTR 35:1` hard brake, or `LIVE`-only tax guards).

| `rclone` Remote Name | Target Backend | Default Role & Portability |
|---|---|---|
| **`usb_vault_crypt`** | Encrypted external SSD mounted at **`/Volumes/TrueFillVault`** | Primary air-gapped offline vault & portable switch medium (`8 yr` Indian Income Tax Sec 149 retention + instant bare-metal restore). |
| **`gdrive_ultra_crypt`** *(optional)* | Google AI Ultra `20 TB` encrypted `rclone crypt` remote | Zero-marginal-cost cloud replica & optional portable staging while active; removable cleanly via `tf-cli archive migrate-off-gdrive`. |

---

## 6. Verification Checklist (Phase 0 Exit Gate)

- [ ] Every `app_*` import compiles directly from `rust-app-scaffold v1.2.3` (`6a22eaa`) with zero copied source files and zero uninspected symbol names.
- [ ] `tf-core` re-exports `pub use app_core::SecretString;`; `crates/arch-tests` (`ARCH-01..13`) verifies zero I/O in `tf-core`, zero trading types inside `app_core`, and `C22` `ActiveUniverseSnapshot` / `MAX_ACTIVE_UNDERLYINGS_PER_BROKER = 1` / `LiveBrokerAccountState` / `host_session_locks` boundaries (`ARCH-13`).
- [ ] `services/api-gateway/Cargo.toml` enables `axum` features `["ws", "multipart"]` and passes `--dump-openapi` diff check against `ui/src/api/schema.d.ts` (including `/api/v1/screener/*`, `/api/v1/analytics/*`, & `/api/v1/host/*`).
- [ ] `vitest` confirms `lightweight-charts` calls `chart.remove()` on unmount and `vite-plugin-pwa` uses `NetworkOnly` for `/api/*`, `/ws/*`, and `/oob-kill/*`.
- [ ] `docker compose -f compose.yaml -f compose.native.yaml --env-file infra/.env.host-auto config -q` validates `compose.yaml` + `compose.native.yaml` with auto-detected `infra/.env.host-auto` (`crates/tf-compute::host_probe` / `tf-cli host detect`, `Docker RAM = clamp(round(total_ram_gb * 0.22), 3 GB, 16 GB)`, `TF_LOCAL_AI_ENGINE_MODE = auto` probing host-native `Splash`/`oMLX` on `127.0.0.1:8000` with `host.docker.internal` passthrough and legacy Ollama fallback) including `truefill-ui` (`nginx:8080`, `/tmp/*`), `truefill-ingress` (`caddy:2.11.9-alpine` host `8080/8443`), `truefill-egress` (`:3128`, admin `:9901` `/dev/tcp`), `truefill-tempo` (`:3200/ready`), `truefill-prometheus` (`:9090`), `truefill-alertmanager` (`:9093`), `truefill-grafana` (`:3000`), and `truefill-openbao` (`:8200`, `IPC_LOCK`, no `disable_mlock`).
- [ ] `compose.native.yaml` resolves all port reconciliations in Section 5.4 with zero localhost collisions; `rclone listremotes` validates pluggable `usb_vault_crypt` (and optional `gdrive_ultra_crypt`).
