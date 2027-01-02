# CP_01 — Control Plane Architecture, ER Schema & Async Eventing (`C24`–`C27`)

## 1. Entity-Relationship Model (`m0025`–`m0028`, 16 New Domain Tables)

```mermaid
erDiagram
  operator_accounts ||--o{ operator_passkeys : owns
  operator_accounts ||--o{ operator_sessions : holds
  operator_accounts ||--o{ operator_recovery_codes : issues
  operator_accounts ||--o{ operator_api_keys : grants
  operator_accounts ||--o{ auth_security_events : logs
  operator_accounts ||--o| ui_operator_preferences : binds
  vault_secret_catalog_meta ||--o{ vault_lifecycle_events : audits
  broker_accounts ||--o{ broker_oauth_states : initiates
  broker_accounts ||--o{ broker_capability_probes : probes
  broker_accounts ||--o{ broker_auth_audit_events : records
```

## 2. Migration Registry (`m0025`–`m0028`, `< 8.5 MB/yr`)
- `m0025_tf_broker_integration_hub.rs` (`4` tables + `12` additive columns on `broker_accounts`): `broker_oauth_states`, `broker_capability_probes`, `broker_egress_ip_checks`, `broker_auth_audit_events`.
- `m0026_tf_vault_manager.rs` (`3` tables): `vault_secret_catalog_meta` (8 pre-seeded 5-domain rows), `vault_lifecycle_events`, `vault_snapshot_runs`.
- `m0027_tf_observability_console.rs` (`3` tables): `monitor_saved_views`, `monitor_incident_bookmarks`, `monitor_storage_audits`.
- `m0028_tf_global_auth_sessions.rs` (`6` tables + FK binding on `ui_operator_preferences`): `operator_accounts`, `operator_passkeys`, `operator_sessions`, `operator_recovery_codes`, `operator_api_keys`, `auth_security_events`.
- Combined TrueFill domain table count across `m0007..m0028`: `120 + 16 = 136` unique domain tables.

## 3. Async Eventing & Concurrency Races (`RACE-27..RACE-32`)
- `RACE-27`: Valkey/process broker-auth mutex preventing concurrent OAuth state overwrites per broker account (`409`).
- `RACE-28`: Exclusive `VaultOpLock` serializing `initialize`, `unseal`, `seal`, `rollback`, `repair`, and `snapshot` (`409 OperationInProgress`).
- `RACE-29`: Non-blocking `try_send` drop-newest log channel (`4096` cap) guaranteeing zero trading-thread jitter under `50k log/s` bursts.
- `RACE-30`: `5 s` previous-refresh-token multi-tab grace window eliminating false logouts while revoking the entire `family_id` on replay `> 5 s`.
- `RACE-31`: `operator_accounts.singleton_guard BOOLEAN DEFAULT TRUE CHECK (singleton_guard = TRUE) UNIQUE` preventing duplicate owners under concurrent `/setup`.
- `RACE-32`: Atomic `<name>.tmp -> fsync -> rename` USB snapshot writes + stale `.tmp` cleanup preventing mid-write USB disconnect corruption.

## 4. NATS Subjects & WebSockets
- `tf.broker.auth.updated.{slug}` / `tf.broker.auth.wiped.{slug}` (carries `kv_version` only — ZERO raw tokens).
- `tf.logs.{service}.{level}` -> JetStream stream `TF_LOGS` (`max_bytes = 256 MiB`, `max_age = 7d`).
- Authenticated UI streams: `/ws/v1/auth/session-events`, `/ws/v1/vault/status`, `/ws/v1/brokers/auth-events`, `/ws/v1/monitor/logs` (`150 ms` batched).

## 5. References
- [C24 Broker Hub](../components/C24_broker_integration_hub_and_auth_console.md) · [C25 Secret Vault](../components/C25_openbao_secret_vault_control_center.md) · [C26 Observability](../components/C26_unified_observability_logs_and_monitoring.md) · [C27 Global Auth](../components/C27_global_auth_sessions_and_zero_trust_perimeter.md)
