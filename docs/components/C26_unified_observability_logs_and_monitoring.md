# C26 — Unified Observability, Live Logs & System Monitor

## 1. Mission & Hard Storage Cap (`<= 1.28 GB`)
C26 delivers a lightweight, bounded observability and live-diagnostics command console (`17 · Logs & Monitor`, route `/monitor`, shortcut `g l`) without heavy Loki/Promtail stacks:
- **Prometheus TSDB**: `--storage.tsdb.retention.time=14d --storage.tsdb.retention.size=512MB`
- **NATS JetStream `TF_LOGS`**: `max_bytes = 256 MiB`, `max_age = 7d`, `DiscardPolicy::Old`
- **Zstd-19 Rolling Log Archive**: `<= 256 MiB`, `14d` retention (hourly trimmer in `event-worker`)
- **Tempo Trace Blocks**: `compactor.compaction.block_retention: 168h` (`<= 256 MiB`)
- **Combined Hard Cap**: `<= 1.28 GB` (`1,374,389,534 B`), statically verified by `crates/arch-tests` (`observability_storage_caps`).

## 2. Non-Blocking Log & Telemetry Architecture (`RACE-29`)

```mermaid
flowchart LR
  Svcs["TrueFill Services"] --> Layer["ScrubbedNatsLogLayer (C12 8-class scrub + try_send drop-newest)"]
  Layer --> Ring["In-RAM Ring (4096 lines)"]
  Layer --> NATS["NATS TF_LOGS (<= 256 MiB)"]
  NATS --> Arch["event-worker Zstd-19 Archiver (<= 256 MiB)"]
  NATS --> WS["api-gateway WS /ws/v1/monitor/logs (150ms batch)"]
  Prom["Prometheus (<= 512 MB)"] --> Proxy["Allowlisted PromQueryId Proxy + Valkey 5m Fallback"]
  Tempo["Tempo (168h)"] --> WF["TraceQL Waterfall Normalizer"]
  Proxy --> UI["17 Logs & Monitor UI (/monitor)"]
  WF --> UI
  WS --> UI
```

## 3. PostgreSQL Schema (`m0027_tf_c26_observability_console.rs`, `< 2.0 MB/yr`)
Zero raw logs or raw timeseries are stored in PostgreSQL:
- `monitor_saved_views` (saved log filter presets)
- `monitor_incident_bookmarks` (pinned log/trace/metric windows)
- `monitor_storage_audits` (periodic 4-bucket byte totals vs `1,374,389,534 B` cap)

## 4. Safety & Redaction Guarantees
- `RACE-29`: `ScrubbedNatsLogLayer` uses non-blocking `try_send` (`50,000` rapid log burst finishes in `< 50 ms` on caller threads; zero trading-thread backpressure).
- `PromQueryId` allowlist enum prevents arbitrary user PromQL injection or TSDB OOMs; degrades gracefully to `degraded: true` Valkey cache when `--profile obs` is stopped.
- Alertmanager proxy hard-blocks silencing `P0` alerts (`403 P0_ALERT_CANNOT_BE_SILENCED`).
- Diagnostic support bundle (`<= 10 MiB`, `.json` + BLAKE3 header) passes through a second `C12` `SecretScrubber` pass (`0/12` canary leaks).

## 5. Related Documents
- [C27 Global Auth & Zero-Trust Perimeter](C27_global_auth_sessions_and_zero_trust_perimeter.md)
- [Observability Guide](../OBSERVABILITY.md)
- [CP_01 Architecture, ER Schema & Async Eventing](subspecs/CP_01_architecture_er_schema_and_async_eventing.md)
