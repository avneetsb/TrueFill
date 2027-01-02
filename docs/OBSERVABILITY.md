# Observability, Distributed Tracing & Alerting

This platform provides automatic monitoring, distributed tracing, API dashboarding, and provisional alerting using **100% free open-source components**. In lean mode (default), services emit Prometheus `/metrics` and structured JSON logs without running monitoring containers; launch the full stack on demand via `make up-obs` (`--profile obs`).

## Telemetry & Alerting Pipeline

```mermaid
flowchart LR
  subgraph Services["Pure-Rust Microservices"]
    API["api-gateway (:3000)"]
    ML["ml-service (:3001)"]
    Demo["api-gateway (:3002)"]
    Worker["event-worker (:9092)"]
  end

  subgraph Obs["Optional Stack (--profile obs)"]
    Prom["Prometheus (:9090)"]
    Tempo["Grafana Tempo (:4318 OTLP)"]
    Alert["Alertmanager (:9093)"]
    Graf["Grafana OSS (/grafana/)"]
  end

  Prom -- "scrape /metrics (10s)" --> API
  Prom -- "scrape /metrics (10s)" --> ML
  Prom -- "scrape /metrics (10s)" --> Demo
  Prom -- "scrape /metrics (10s)" --> Worker
  API -. "OTLP spans (when endpoint set)" .-> Tempo
  ML -. "OTLP spans (when endpoint set)" .-> Tempo
  Demo -. "OTLP spans (when endpoint set)" .-> Tempo
  Worker -. "OTLP spans (when endpoint set)" .-> Tempo
  Prom -- "alert rules (alerts.yml)" --> Alert
  Graf --> Prom
  Graf --> Tempo
  Graf --> Alert
```

## Activating Observability (`--profile obs`)

```bash
make up-obs
# Sets OTEL_EXPORTER_OTLP_ENDPOINT=http://tempo:4318/v1/traces and starts
# tempo, prometheus, alertmanager, and grafana alongside the core stack.
```

Pre-provisioned Grafana dashboards at `http://127.0.0.1:8080/grafana/`:
1. **Platform Overview & Alerts** (`platform-overview`, incl. Background Jobs, DLQ/Dropped Writes, and Async Pool Permits panels)
2. **Automatic API Observability** (`api-observability`)

## Automatic API Dashboarding Contract

Every HTTP microservice MUST wrap its final Axum router with `app_http::observe_router(app, service_name)` (enforced by `scripts/check-architecture.sh`). That single line automatically emits:
- `http_requests_total{service, method, route, status}`
- `http_request_duration_seconds{service, method, route}` (histogram for p50/p95/p99)
- `http_requests_in_flight{service}`
- Security headers (`x-content-type-options: nosniff`, `cache-control: no-store` on `/api/*`)
- Default 2 MiB request body limit (`DefaultBodyLimit::max`)
- Structured `tracing::info_span!("http.request", ...)` with `x-request-id` and `traceparent` propagation.

## Worker & Job Metrics

- `event_worker_dlq_total{subject}` — malformed JetStream payloads routed to `dlq.*`
- `jobs_enqueued_total{kind}`, `jobs_completed_total{kind}`, `jobs_failed_total{kind}`, `jobs_active`, `job_duration_seconds{kind}`
- `scaffold_demo_e2e_runs_total{result}`, `scaffold_demo_alert_active`

## Provisional Demo Alerts

Defined in `infra/observability/prometheus/alerts.yml`:
- `ServiceDown` (critical when `up == 0` for 30s)
- `HighHttpErrorRate` (warning when 5xx rate > 5%)
- `HighHttpLatencyP95` (warning when p95 > 500ms)
- `BackgroundJobFailures` (warning when `jobs_failed_total` increases over 15m)
- `EventWorkerDlqSpike` (warning when `event_worker_dlq_total` increases over 10m)
- `WritePoolDroppedEvents` (critical when `write_pool_dropped_total` increases over 5m)
- `AsyncPoolExhausted` (warning when `app_async_pool_available == 0` for 1m)
- `HighInFlightRequests` (warning when `http_requests_in_flight > 50` for 2m)
- `ScaffoldDemoAlertTriggered` (interactive demo alert toggled from the UI **TrueFill** tab or `POST /demo/api/v1/demo/alert`)
- `ProvisionalDemoHeartbeat` (informational pipeline verification)

Optional personal push alerts (ntfy or HMAC-signed webhook) are provided by `crates/app-notify`. For zero-SPOF delivery even when `api-gateway` is down, set `ALERTMANAGER_FALLBACK_WEBHOOK_URL` in `.env` so Alertmanager sends directly via Envoy (`EGRESS_PROXY_URL`).

## Phase 5 Bounded Observability Control Plane (`C26`, `<= 1.28 GB`)

TrueFill enforces a permanent `<= 1.28 GB` (`1,374,389,534 B`) combined monitoring cap (`Prometheus <= 512 MB / 14d`, `NATS TF_LOGS <= 256 MiB / 7d`, `Zstd-19 rolling archive <= 256 MiB / 14d` at `/data/log-archive`, `Tempo <= 168h` at `/var/tempo`) with non-blocking `ScrubbedNatsLogLayer` (`RACE-29`, drop-before-scrub), allowlisted `PromQueryId` range queries (12 compiled templates) + Valkey 5-minute fallback when `--profile obs` is stopped, real `150 ms` batched WebSocket streaming (`/ws/v1/monitor/logs` with CSWSH origin validation and session revocation close), authoritative server-side `P0` silence blocking (`403 P0_ALERT_CANNOT_BE_SILENCED`), PostgreSQL `m0027` metadata persistence (`monitor_saved_views`, `monitor_incident_bookmarks`, `monitor_storage_audits`), `tf-cli monitor` live HTTP/WS commands, and dual-scrubbed `<= 10 MiB` BLAKE3 support bundles.

Additional C26 Prometheus alerts (`infra/observability/prometheus/alerts.yml`) and Grafana panels (`infra/observability/grafana/dashboards/platform-overview.json`, panels 9–10):
- `ObservabilityStorageNearCap` (warning when utilization `>= 90%`)
- `ObservabilityStorageCritical` (critical/P0 when utilization `> 98%`)
- `LogLayerDroppedEvents` (warning when `rate(tf_logs_dropped_total[5m]) > 0`)

See [C26 Unified Observability, Live Logs & System Monitor](spec/components/C26_unified_observability_logs_and_monitoring.md).
