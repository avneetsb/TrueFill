//! Durable PostgreSQL 17 repository backing Global Auth, Sessions, Passkeys, Recovery Codes,
//! Scoped Read-Only API Keys, Security Audit Events, and `ui_operator_preferences`.
//!
//! Uses parameterized SQL via `app_pools::DbPool` (SeaORM `Statement::from_sql_and_values`).

use std::net::IpAddr;

use app_core::{AppError, AppResult};
use app_pools::DbPool;
use app_pools::sea_orm::{ConnectionTrait, DatabaseBackend, Statement, TransactionTrait, Value};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::api_keys::ApiKeyScope;
use crate::session_store::{AuthSecurityAudit, SessionRecord};
use crate::totp_mfa::RecoveryCodeRecord;
use crate::webauthn::StoredPasskey;

/// Persisted singleton owner account matching `operator_accounts` (`m0028` + `m0029`).
#[derive(Debug, Clone)]
pub struct DbOperatorAccount {
    /// Singleton operator UUID.
    pub operator_id: Uuid,
    /// Operator username (`3..=64` chars).
    pub username: String,
    /// Argon2id PHC password hash.
    pub password_phc: String,
    /// `XChaCha20-Poly1305` `TFA1`-enveloped TOTP secret bytes.
    pub totp_secret_enc: Vec<u8>,
    /// Whether TOTP 2FA is active.
    pub totp_enabled: bool,
    /// Monotonic last accepted 30s TOTP step (single-window replay guard).
    pub last_totp_step: i64,
    /// Prompt operator to re-pair phone authenticator after recovery-code sign-in.
    pub needs_totp_repair: bool,
    /// Browser idle auto-lock timeout in minutes (`1..=240`).
    pub idle_lock_minutes: u32,
    /// Maximum session lifetime in hours (`1..=24`).
    pub max_session_hours: u32,
    /// Consecutive failed authentication attempts.
    pub failed_login_count: u32,
    /// Active brute-force lockout expiry timestamp.
    pub locked_until: Option<DateTime<Utc>>,
}

/// Persisted operator UI accessibility & cockpit preferences (`m0020`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DbUiPreferences {
    /// Owner operator UUID.
    pub operator_id: Uuid,
    /// Default cockpit mode (`PAPER` or `LIVE`).
    pub default_mode: String,
    /// WebSocket conflation interval in ms (`50..=1000`).
    pub ws_conflation_ms: i32,
    /// Whether P0 audio siren is enabled.
    pub p0_audio_siren_enabled: bool,
    /// Okabe-Ito colorblind-safe high-contrast palette toggle (`00.5`).
    pub colorblind_palette: bool,
    /// Pinned underlyings list.
    pub pinned_underlyings: Vec<String>,
    /// Last update timestamp.
    pub updated_at: DateTime<Utc>,
}

/// Persisted API key row from `operator_api_keys` (zero plaintext token).
#[derive(Debug, Clone)]
pub struct DbApiKeyRow {
    /// Unique key UUID.
    pub key_id: Uuid,
    /// Owner operator UUID.
    pub operator_id: Uuid,
    /// Friendly label.
    pub label: String,
    /// Short non-secret prefix (`tf_ak_...`).
    pub key_prefix: String,
    /// Keyed HMAC-SHA256 hash bytes.
    pub key_hash: [u8; 32],
    /// Granted strictly read-only scopes.
    pub scopes: Vec<ApiKeyScope>,
    /// Optional expiration timestamp.
    pub expires_at: Option<DateTime<Utc>>,
    /// Throttled last-used timestamp.
    pub last_used_at: Option<DateTime<Utc>>,
    /// Revocation timestamp if revoked.
    pub revoked_at: Option<DateTime<Utc>>,
    /// Creation timestamp.
    pub created_at: DateTime<Utc>,
}

/// Category counts returned alongside `auth_security_events` queries (`01.7`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SecurityEventCounts {
    /// Total events recorded.
    pub all: i64,
    /// Sign-in, setup, lock, unlock, and session lifecycle events.
    pub sign_ins: i64,
    /// Step-up 2FA, password rotation, recovery code regen, and passkey events.
    pub step_up: i64,
    /// Failed logins, lockouts, and refresh-reuse family revocations.
    pub failed_lockouts: i64,
    /// Scoped read-only API key creation/revocation events.
    pub api_keys: i64,
}

/// Rolling 7-day authentication failure & lockout metrics (`01.4` KPI tile).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SevenDayAuthStats {
    /// Failed sign-in or unlock attempts in the last 7 days.
    pub failed_logins_7d: i64,
    /// Brute-force lockouts triggered in the last 7 days.
    pub lockouts_7d: i64,
}

/// Parameterized PostgreSQL repository for auth & security tables.
#[derive(Clone)]
pub struct AuthPgRepository {
    db: DbPool,
}

fn normalize_ip(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Ok(ip) = trimmed.parse::<IpAddr>() {
        return ip.to_string();
    }
    "127.0.0.1".to_string()
}

fn is_unique_violation(err: &app_pools::sea_orm::DbErr) -> bool {
    let msg = err.to_string();
    msg.contains("23505") || msg.to_ascii_lowercase().contains("duplicate key")
}

/// Map an event type into its `01.7` UI audit filter category.
#[must_use]
pub fn classify_event_category(event_type: &str) -> &'static str {
    if event_type.starts_with("API_KEY_") {
        "api_keys"
    } else if event_type.starts_with("FAILED_")
        || event_type == "LOGIN_LOCKOUT_TRIGGERED"
        || event_type == "REFRESH_REUSE_FAMILY_REVOKED"
    {
        "failed_lockouts"
    } else if event_type.starts_with("STEP_UP_TOTP_")
        || event_type == "PASSWORD_CHANGED"
        || event_type == "TOTP_REPAIRED"
        || event_type == "RECOVERY_CODES_REGENERATED"
        || event_type.starts_with("PASSKEY_")
    {
        "step_up"
    } else {
        "sign_ins"
    }
}

impl AuthPgRepository {
    /// Wrap a pooled [`DbPool`].
    #[must_use]
    pub fn new(db: DbPool) -> Self {
        Self { db }
    }

    /// Load the singleton operator account, if initialized.
    pub async fn load_owner(&self) -> AppResult<Option<DbOperatorAccount>> {
        let stmt = Statement::from_string(
            DatabaseBackend::Postgres,
            "SELECT operator_id, username, password_phc, totp_secret_enc, totp_enabled, \
                    last_totp_step, needs_totp_repair, idle_lock_minutes, max_session_hours, \
                    failed_login_count, locked_until \
             FROM operator_accounts \
             WHERE singleton_guard = TRUE \
             LIMIT 1"
                .to_string(),
        );
        let row = self
            .db
            .conn()
            .query_one_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("load_owner failed: {e}")))?;
        let Some(row) = row else {
            return Ok(None);
        };
        let idle: i32 = row
            .try_get("", "idle_lock_minutes")
            .map_err(|e| AppError::Database(format!("idle_lock_minutes decode: {e}")))?;
        let max_h: i32 = row
            .try_get("", "max_session_hours")
            .map_err(|e| AppError::Database(format!("max_session_hours decode: {e}")))?;
        let fails: i32 = row
            .try_get("", "failed_login_count")
            .map_err(|e| AppError::Database(format!("failed_login_count decode: {e}")))?;
        Ok(Some(DbOperatorAccount {
            operator_id: row
                .try_get("", "operator_id")
                .map_err(|e| AppError::Database(format!("operator_id decode: {e}")))?,
            username: row
                .try_get("", "username")
                .map_err(|e| AppError::Database(format!("username decode: {e}")))?,
            password_phc: row
                .try_get("", "password_phc")
                .map_err(|e| AppError::Database(format!("password_phc decode: {e}")))?,
            totp_secret_enc: row
                .try_get("", "totp_secret_enc")
                .map_err(|e| AppError::Database(format!("totp_secret_enc decode: {e}")))?,
            totp_enabled: row
                .try_get("", "totp_enabled")
                .map_err(|e| AppError::Database(format!("totp_enabled decode: {e}")))?,
            last_totp_step: row
                .try_get("", "last_totp_step")
                .map_err(|e| AppError::Database(format!("last_totp_step decode: {e}")))?,
            needs_totp_repair: row
                .try_get("", "needs_totp_repair")
                .map_err(|e| AppError::Database(format!("needs_totp_repair decode: {e}")))?,
            idle_lock_minutes: idle.max(1) as u32,
            max_session_hours: max_h.max(1) as u32,
            failed_login_count: fails.max(0) as u32,
            locked_until: row
                .try_get("", "locked_until")
                .map_err(|e| AppError::Database(format!("locked_until decode: {e}")))?,
        }))
    }

    /// Insert the singleton owner account (`RACE-31` enforced by `UNIQUE singleton_guard`) and
    /// atomically seed recovery codes + default `ui_operator_preferences`.
    pub async fn insert_singleton_owner(
        &self,
        account: &DbOperatorAccount,
        recovery_codes: &[RecoveryCodeRecord],
    ) -> AppResult<()> {
        let tx = self
            .db
            .conn()
            .begin()
            .await
            .map_err(|e| AppError::Database(format!("begin setup tx failed: {e}")))?;

        let stmt = Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "INSERT INTO operator_accounts ( \
                 operator_id, singleton_guard, username, password_phc, totp_secret_enc, \
                 totp_enabled, last_totp_step, needs_totp_repair, idle_lock_minutes, \
                 max_session_hours, failed_login_count, locked_until \
             ) VALUES ($1, TRUE, $2, $3, $4, $5, $6, $7, $8, $9, 0, NULL)",
            [
                account.operator_id.into(),
                account.username.clone().into(),
                account.password_phc.clone().into(),
                account.totp_secret_enc.clone().into(),
                account.totp_enabled.into(),
                account.last_totp_step.into(),
                account.needs_totp_repair.into(),
                (account.idle_lock_minutes as i32).into(),
                (account.max_session_hours as i32).into(),
            ],
        );
        if let Err(err) = tx.execute_raw(stmt).await {
            if is_unique_violation(&err) {
                return Err(AppError::Forbidden(
                    "singleton operator account already configured (RACE-31)".to_string(),
                ));
            }
            return Err(AppError::Database(format!(
                "insert_singleton_owner failed: {err}"
            )));
        }

        for rec in recovery_codes {
            let r_stmt = Statement::from_sql_and_values(
                DatabaseBackend::Postgres,
                "INSERT INTO operator_recovery_codes (code_id, operator_id, code_phc, used_at) \
                 VALUES ($1, $2, $3, $4)",
                [
                    rec.code_id.into(),
                    account.operator_id.into(),
                    rec.code_phc.clone().into(),
                    rec.used_at.into(),
                ],
            );
            tx.execute_raw(r_stmt)
                .await
                .map_err(|e| AppError::Database(format!("insert recovery code failed: {e}")))?;
        }

        let pref_stmt = Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "INSERT INTO ui_operator_preferences (operator_id) VALUES ($1) \
             ON CONFLICT (operator_id) DO NOTHING",
            [account.operator_id.into()],
        );
        tx.execute_raw(pref_stmt)
            .await
            .map_err(|e| AppError::Database(format!("init ui_operator_preferences failed: {e}")))?;

        tx.commit()
            .await
            .map_err(|e| AppError::Database(format!("commit setup tx failed: {e}")))?;
        Ok(())
    }

    /// Persist a new Argon2id password hash.
    pub async fn update_password_phc(&self, operator_id: Uuid, phc: &str) -> AppResult<()> {
        let stmt = Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "UPDATE operator_accounts SET password_phc = $2, updated_at = NOW() \
             WHERE operator_id = $1",
            [operator_id.into(), phc.to_string().into()],
        );
        self.db
            .conn()
            .execute_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("update_password_phc failed: {e}")))?;
        Ok(())
    }

    /// Rotate the AEAD-encrypted TOTP secret, resetting `last_totp_step` and clearing `needs_totp_repair`.
    pub async fn update_totp_secret(&self, operator_id: Uuid, secret_enc: &[u8]) -> AppResult<()> {
        let stmt = Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "UPDATE operator_accounts \
             SET totp_secret_enc = $2, totp_enabled = TRUE, last_totp_step = 0, \
                 needs_totp_repair = FALSE, updated_at = NOW() \
             WHERE operator_id = $1",
            [operator_id.into(), secret_enc.to_vec().into()],
        );
        self.db
            .conn()
            .execute_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("update_totp_secret failed: {e}")))?;
        Ok(())
    }

    /// Flag or clear `needs_totp_repair` (set after recovery-code sign-in).
    pub async fn set_needs_totp_repair(&self, operator_id: Uuid, needed: bool) -> AppResult<()> {
        let stmt = Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "UPDATE operator_accounts SET needs_totp_repair = $2, updated_at = NOW() \
             WHERE operator_id = $1",
            [operator_id.into(), needed.into()],
        );
        self.db
            .conn()
            .execute_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("set_needs_totp_repair failed: {e}")))?;
        Ok(())
    }

    /// Atomically advance `last_totp_step` if and only if `new_step > last_totp_step`.
    /// Returns `true` when the step was claimed (preventing single-window TOTP replay across restarts).
    pub async fn advance_totp_step_atomic(
        &self,
        operator_id: Uuid,
        new_step: i64,
    ) -> AppResult<bool> {
        let stmt = Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "UPDATE operator_accounts \
             SET last_totp_step = $2, updated_at = NOW() \
             WHERE operator_id = $1 AND last_totp_step < $2",
            [operator_id.into(), new_step.into()],
        );
        let res = self
            .db
            .conn()
            .execute_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("advance_totp_step_atomic failed: {e}")))?;
        Ok(res.rows_affected() == 1)
    }

    /// Update idle lock and max session lifetime preferences on `operator_accounts`.
    pub async fn update_security_settings(
        &self,
        operator_id: Uuid,
        idle_lock_minutes: u32,
        max_session_hours: u32,
    ) -> AppResult<()> {
        let stmt = Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "UPDATE operator_accounts \
             SET idle_lock_minutes = $2, max_session_hours = $3, updated_at = NOW() \
             WHERE operator_id = $1",
            [
                operator_id.into(),
                (idle_lock_minutes.clamp(1, 240) as i32).into(),
                (max_session_hours.clamp(1, 24) as i32).into(),
            ],
        );
        self.db
            .conn()
            .execute_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("update_security_settings failed: {e}")))?;
        Ok(())
    }

    /// Persist brute-force lockout counters and deadline on `operator_accounts`.
    pub async fn update_lockout_state(
        &self,
        operator_id: Uuid,
        failed_login_count: u32,
        locked_until: Option<DateTime<Utc>>,
    ) -> AppResult<()> {
        let stmt = Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "UPDATE operator_accounts \
             SET failed_login_count = $2, locked_until = $3, updated_at = NOW() \
             WHERE operator_id = $1",
            [
                operator_id.into(),
                (failed_login_count as i32).into(),
                locked_until.into(),
            ],
        );
        self.db
            .conn()
            .execute_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("update_lockout_state failed: {e}")))?;
        Ok(())
    }

    /// Atomically replace all recovery codes for `operator_id`.
    pub async fn replace_recovery_codes(
        &self,
        operator_id: Uuid,
        codes: &[RecoveryCodeRecord],
    ) -> AppResult<()> {
        let tx = self
            .db
            .conn()
            .begin()
            .await
            .map_err(|e| AppError::Database(format!("begin recovery tx failed: {e}")))?;
        tx.execute_raw(Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "DELETE FROM operator_recovery_codes WHERE operator_id = $1",
            [operator_id.into()],
        ))
        .await
        .map_err(|e| AppError::Database(format!("delete old recovery codes failed: {e}")))?;
        for rec in codes {
            tx.execute_raw(Statement::from_sql_and_values(
                DatabaseBackend::Postgres,
                "INSERT INTO operator_recovery_codes (code_id, operator_id, code_phc, used_at) \
                 VALUES ($1, $2, $3, $4)",
                [
                    rec.code_id.into(),
                    operator_id.into(),
                    rec.code_phc.clone().into(),
                    rec.used_at.into(),
                ],
            ))
            .await
            .map_err(|e| AppError::Database(format!("insert recovery code failed: {e}")))?;
        }
        tx.commit()
            .await
            .map_err(|e| AppError::Database(format!("commit recovery tx failed: {e}")))?;
        Ok(())
    }

    /// Load all recovery code rows (including used timestamps) for `operator_id`.
    pub async fn load_recovery_codes(
        &self,
        operator_id: Uuid,
    ) -> AppResult<Vec<RecoveryCodeRecord>> {
        let stmt = Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "SELECT code_id, code_phc, used_at FROM operator_recovery_codes \
             WHERE operator_id = $1 ORDER BY created_at ASC",
            [operator_id.into()],
        );
        let rows = self
            .db
            .conn()
            .query_all_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("load_recovery_codes failed: {e}")))?;
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            out.push(RecoveryCodeRecord {
                code_id: row
                    .try_get("", "code_id")
                    .map_err(|e| AppError::Database(format!("code_id decode: {e}")))?,
                code_phc: row
                    .try_get("", "code_phc")
                    .map_err(|e| AppError::Database(format!("code_phc decode: {e}")))?,
                used_at: row
                    .try_get("", "used_at")
                    .map_err(|e| AppError::Database(format!("used_at decode: {e}")))?,
            });
        }
        Ok(out)
    }

    /// Atomically mark a recovery code consumed (`WHERE used_at IS NULL`).
    pub async fn mark_recovery_code_used_atomic(
        &self,
        code_id: Uuid,
        now: DateTime<Utc>,
    ) -> AppResult<bool> {
        let stmt = Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "UPDATE operator_recovery_codes SET used_at = $2 \
             WHERE code_id = $1 AND used_at IS NULL",
            [code_id.into(), now.into()],
        );
        let res = self
            .db
            .conn()
            .execute_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("mark_recovery_code_used failed: {e}")))?;
        Ok(res.rows_affected() == 1)
    }

    /// Persist a newly issued operator session.
    pub async fn insert_session(&self, rec: &SessionRecord) -> AppResult<()> {
        let ip = normalize_ip(&rec.ip_addr);
        let stmt = Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "INSERT INTO operator_sessions ( \
                 session_id, family_id, operator_id, refresh_token_hash, prev_refresh_token_hash, \
                 prev_token_grace_until, device_label, user_agent_short, ip_addr, is_locked, \
                 last_seen_at, expires_at, revoked_at, revoke_reason, auth_method \
             ) VALUES ( \
                 $1, $2, $3, $4, $5, $6, $7, $8, CAST($9 AS INET), $10, $11, $12, $13, $14, $15 \
             )",
            [
                rec.session_id.into(),
                rec.family_id.into(),
                rec.operator_id.into(),
                rec.refresh_token_hash.to_vec().into(),
                rec.prev_refresh_token_hash.map(|b| b.to_vec()).into(),
                rec.prev_token_grace_until.into(),
                rec.device_label.clone().into(),
                rec.user_agent_short.clone().into(),
                ip.into(),
                rec.is_locked.into(),
                rec.last_seen_at.into(),
                rec.expires_at.into(),
                rec.revoked_at.into(),
                rec.revoke_reason.clone().into(),
                rec.auth_method.clone().into(),
            ],
        );
        self.db
            .conn()
            .execute_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("insert_session failed: {e}")))?;
        Ok(())
    }

    /// Load all non-revoked, unexpired sessions for startup hydration.
    pub async fn load_active_sessions(
        &self,
        owner_username: &str,
    ) -> AppResult<Vec<SessionRecord>> {
        let stmt = Statement::from_string(
            DatabaseBackend::Postgres,
            "SELECT session_id, family_id, operator_id, refresh_token_hash, prev_refresh_token_hash, \
                    prev_token_grace_until, device_label, user_agent_short, host(ip_addr) AS ip_str, \
                    is_locked, last_seen_at, expires_at, revoked_at, revoke_reason, auth_method \
             FROM operator_sessions \
             WHERE revoked_at IS NULL AND expires_at > NOW() \
             ORDER BY last_seen_at DESC \
             LIMIT 200"
                .to_string(),
        );
        let rows = self
            .db
            .conn()
            .query_all_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("load_active_sessions failed: {e}")))?;
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let hash_vec: Vec<u8> = row
                .try_get("", "refresh_token_hash")
                .map_err(|e| AppError::Database(format!("refresh_token_hash decode: {e}")))?;
            let Ok(refresh_token_hash) = <[u8; 32]>::try_from(hash_vec.as_slice()) else {
                continue;
            };
            let prev_vec: Option<Vec<u8>> = row
                .try_get("", "prev_refresh_token_hash")
                .map_err(|e| AppError::Database(format!("prev_refresh_token_hash decode: {e}")))?;
            let prev_refresh_token_hash = prev_vec.and_then(|v| <[u8; 32]>::try_from(v).ok());
            out.push(SessionRecord {
                session_id: row
                    .try_get("", "session_id")
                    .map_err(|e| AppError::Database(format!("session_id decode: {e}")))?,
                family_id: row
                    .try_get("", "family_id")
                    .map_err(|e| AppError::Database(format!("family_id decode: {e}")))?,
                operator_id: row
                    .try_get("", "operator_id")
                    .map_err(|e| AppError::Database(format!("operator_id decode: {e}")))?,
                username: owner_username.to_string(),
                refresh_token_hash,
                prev_refresh_token_hash,
                prev_token_grace_until: row
                    .try_get("", "prev_token_grace_until")
                    .map_err(|e| AppError::Database(format!("grace_until decode: {e}")))?,
                grace_access_token: None,
                grace_refresh_token: None,
                grace_csrf_token: None,
                device_label: row
                    .try_get("", "device_label")
                    .map_err(|e| AppError::Database(format!("device_label decode: {e}")))?,
                user_agent_short: row
                    .try_get("", "user_agent_short")
                    .map_err(|e| AppError::Database(format!("user_agent_short decode: {e}")))?,
                ip_addr: row
                    .try_get("", "ip_str")
                    .map_err(|e| AppError::Database(format!("ip_str decode: {e}")))?,
                is_locked: row
                    .try_get("", "is_locked")
                    .map_err(|e| AppError::Database(format!("is_locked decode: {e}")))?,
                last_seen_at: row
                    .try_get("", "last_seen_at")
                    .map_err(|e| AppError::Database(format!("last_seen_at decode: {e}")))?,
                expires_at: row
                    .try_get("", "expires_at")
                    .map_err(|e| AppError::Database(format!("expires_at decode: {e}")))?,
                revoked_at: row
                    .try_get("", "revoked_at")
                    .map_err(|e| AppError::Database(format!("revoked_at decode: {e}")))?,
                revoke_reason: row
                    .try_get("", "revoke_reason")
                    .map_err(|e| AppError::Database(format!("revoke_reason decode: {e}")))?,
                auth_method: row
                    .try_get("", "auth_method")
                    .unwrap_or_else(|_| "password_totp".to_string()),
            });
        }
        Ok(out)
    }

    /// Update refresh rotation hashes and `RACE-30` grace deadline.
    pub async fn update_session_rotation(
        &self,
        session_id: Uuid,
        new_hash: &[u8; 32],
        prev_hash: &[u8; 32],
        grace_until: DateTime<Utc>,
        now: DateTime<Utc>,
    ) -> AppResult<()> {
        let stmt = Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "UPDATE operator_sessions \
             SET refresh_token_hash = $2, prev_refresh_token_hash = $3, \
                 prev_token_grace_until = $4, last_seen_at = $5 \
             WHERE session_id = $1 AND revoked_at IS NULL",
            [
                session_id.into(),
                new_hash.to_vec().into(),
                prev_hash.to_vec().into(),
                grace_until.into(),
                now.into(),
            ],
        );
        self.db
            .conn()
            .execute_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("update_session_rotation failed: {e}")))?;
        Ok(())
    }

    /// Toggle idle-lock flag on a persisted session.
    pub async fn set_session_locked(
        &self,
        session_id: Uuid,
        is_locked: bool,
        now: DateTime<Utc>,
    ) -> AppResult<()> {
        let stmt = Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "UPDATE operator_sessions SET is_locked = $2, last_seen_at = $3 \
             WHERE session_id = $1 AND revoked_at IS NULL",
            [session_id.into(), is_locked.into(), now.into()],
        );
        self.db
            .conn()
            .execute_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("set_session_locked failed: {e}")))?;
        Ok(())
    }

    /// Revoke a single session in PostgreSQL.
    pub async fn revoke_session(
        &self,
        session_id: Uuid,
        reason: &str,
        now: DateTime<Utc>,
    ) -> AppResult<()> {
        let stmt = Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "UPDATE operator_sessions \
             SET revoked_at = $2, revoke_reason = $3 \
             WHERE session_id = $1 AND revoked_at IS NULL",
            [session_id.into(), now.into(), reason.to_string().into()],
        );
        self.db
            .conn()
            .execute_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("revoke_session failed: {e}")))?;
        Ok(())
    }

    /// Revoke all sessions belonging to `family_id`.
    pub async fn revoke_family(
        &self,
        family_id: Uuid,
        reason: &str,
        now: DateTime<Utc>,
    ) -> AppResult<u64> {
        let stmt = Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "UPDATE operator_sessions \
             SET revoked_at = $2, revoke_reason = $3 \
             WHERE family_id = $1 AND revoked_at IS NULL",
            [family_id.into(), now.into(), reason.to_string().into()],
        );
        let res = self
            .db
            .conn()
            .execute_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("revoke_family failed: {e}")))?;
        Ok(res.rows_affected())
    }

    /// Revoke all active sessions except `keep_session_id`.
    pub async fn revoke_others(&self, keep_session_id: Uuid, now: DateTime<Utc>) -> AppResult<u64> {
        let stmt = Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "UPDATE operator_sessions \
             SET revoked_at = $2, revoke_reason = 'REVOKE_OTHERS' \
             WHERE session_id <> $1 AND revoked_at IS NULL",
            [keep_session_id.into(), now.into()],
        );
        let res = self
            .db
            .conn()
            .execute_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("revoke_others failed: {e}")))?;
        Ok(res.rows_affected())
    }

    /// Revoke all active sessions across all devices.
    pub async fn revoke_all(&self, reason: &str, now: DateTime<Utc>) -> AppResult<u64> {
        let stmt = Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "UPDATE operator_sessions \
             SET revoked_at = $1, revoke_reason = $2 \
             WHERE revoked_at IS NULL",
            [now.into(), reason.to_string().into()],
        );
        let res = self
            .db
            .conn()
            .execute_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("revoke_all failed: {e}")))?;
        Ok(res.rows_affected())
    }

    /// Insert a registered passkey.
    pub async fn insert_passkey(&self, pk: &StoredPasskey) -> AppResult<()> {
        let stmt = Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "INSERT INTO operator_passkeys ( \
                 credential_id, operator_id, label, cose_public_key, sign_count, transports, \
                 created_at, last_used_at \
             ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
            [
                pk.credential_id.clone().into(),
                pk.operator_id.into(),
                pk.label.clone().into(),
                pk.cose_public_key.clone().into(),
                i64::from(pk.sign_count).into(),
                Value::Array(
                    app_pools::sea_orm::sea_query::ArrayType::String,
                    Some(Box::new(
                        pk.transports
                            .iter()
                            .map(|s| Value::from(s.clone()))
                            .collect(),
                    )),
                ),
                pk.created_at.into(),
                pk.last_used_at.into(),
            ],
        );
        self.db
            .conn()
            .execute_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("insert_passkey failed: {e}")))?;
        Ok(())
    }

    /// Load all registered passkeys.
    pub async fn load_all_passkeys(&self) -> AppResult<Vec<StoredPasskey>> {
        let stmt = Statement::from_string(
            DatabaseBackend::Postgres,
            "SELECT credential_id, operator_id, label, cose_public_key, sign_count, transports, \
                    created_at, last_used_at \
             FROM operator_passkeys ORDER BY created_at DESC LIMIT 64"
                .to_string(),
        );
        let rows = self
            .db
            .conn()
            .query_all_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("load_all_passkeys failed: {e}")))?;
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let sc: i64 = row
                .try_get("", "sign_count")
                .map_err(|e| AppError::Database(format!("sign_count decode: {e}")))?;
            out.push(StoredPasskey {
                credential_id: row
                    .try_get("", "credential_id")
                    .map_err(|e| AppError::Database(format!("credential_id decode: {e}")))?,
                operator_id: row
                    .try_get("", "operator_id")
                    .map_err(|e| AppError::Database(format!("operator_id decode: {e}")))?,
                label: row
                    .try_get("", "label")
                    .map_err(|e| AppError::Database(format!("label decode: {e}")))?,
                cose_public_key: row
                    .try_get("", "cose_public_key")
                    .map_err(|e| AppError::Database(format!("cose_public_key decode: {e}")))?,
                sign_count: sc.max(0) as u32,
                transports: row
                    .try_get("", "transports")
                    .unwrap_or_else(|_| vec!["internal".to_string()]),
                created_at: row
                    .try_get("", "created_at")
                    .map_err(|e| AppError::Database(format!("created_at decode: {e}")))?,
                last_used_at: row
                    .try_get("", "last_used_at")
                    .map_err(|e| AppError::Database(format!("last_used_at decode: {e}")))?,
            });
        }
        Ok(out)
    }

    /// Update monotonic `sign_count` and `last_used_at` on a passkey.
    pub async fn update_passkey_usage(
        &self,
        credential_id: &[u8],
        sign_count: u32,
        now: DateTime<Utc>,
    ) -> AppResult<()> {
        let stmt = Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "UPDATE operator_passkeys SET sign_count = $2, last_used_at = $3 \
             WHERE credential_id = $1",
            [
                credential_id.to_vec().into(),
                i64::from(sign_count).into(),
                now.into(),
            ],
        );
        self.db
            .conn()
            .execute_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("update_passkey_usage failed: {e}")))?;
        Ok(())
    }

    /// Delete a registered passkey by credential ID.
    pub async fn delete_passkey(&self, credential_id: &[u8]) -> AppResult<u64> {
        let stmt = Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "DELETE FROM operator_passkeys WHERE credential_id = $1",
            [credential_id.to_vec().into()],
        );
        let res = self
            .db
            .conn()
            .execute_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("delete_passkey failed: {e}")))?;
        Ok(res.rows_affected())
    }

    /// Insert a scoped read-only API key metadata + HMAC hash row.
    pub async fn insert_api_key(&self, row: &DbApiKeyRow) -> AppResult<()> {
        let scope_vals: Vec<Value> = row
            .scopes
            .iter()
            .map(|s| Value::from(s.as_str().to_string()))
            .collect();
        let stmt = Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "INSERT INTO operator_api_keys ( \
                 key_id, operator_id, label, key_prefix, key_hash, scopes, expires_at, \
                 last_used_at, revoked_at, created_at \
             ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
            [
                row.key_id.into(),
                row.operator_id.into(),
                row.label.clone().into(),
                row.key_prefix.clone().into(),
                row.key_hash.to_vec().into(),
                Value::Array(
                    app_pools::sea_orm::sea_query::ArrayType::String,
                    Some(Box::new(scope_vals)),
                ),
                row.expires_at.into(),
                row.last_used_at.into(),
                row.revoked_at.into(),
                row.created_at.into(),
            ],
        );
        self.db
            .conn()
            .execute_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("insert_api_key failed: {e}")))?;
        Ok(())
    }

    /// Load all scoped API keys for startup hydration.
    pub async fn load_all_api_keys(&self) -> AppResult<Vec<DbApiKeyRow>> {
        let stmt = Statement::from_string(
            DatabaseBackend::Postgres,
            "SELECT key_id, operator_id, label, key_prefix, key_hash, scopes, expires_at, \
                    last_used_at, revoked_at, created_at \
             FROM operator_api_keys ORDER BY created_at DESC LIMIT 200"
                .to_string(),
        );
        let rows = self
            .db
            .conn()
            .query_all_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("load_all_api_keys failed: {e}")))?;
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let hash_vec: Vec<u8> = row
                .try_get("", "key_hash")
                .map_err(|e| AppError::Database(format!("key_hash decode: {e}")))?;
            let Ok(key_hash) = <[u8; 32]>::try_from(hash_vec.as_slice()) else {
                continue;
            };
            let raw_scopes: Vec<String> = row
                .try_get("", "scopes")
                .map_err(|e| AppError::Database(format!("scopes decode: {e}")))?;
            let scopes: Vec<ApiKeyScope> = raw_scopes
                .iter()
                .filter_map(|s| ApiKeyScope::parse_strict(s).ok())
                .collect();
            if scopes.is_empty() {
                continue;
            }
            out.push(DbApiKeyRow {
                key_id: row
                    .try_get("", "key_id")
                    .map_err(|e| AppError::Database(format!("key_id decode: {e}")))?,
                operator_id: row
                    .try_get("", "operator_id")
                    .map_err(|e| AppError::Database(format!("operator_id decode: {e}")))?,
                label: row
                    .try_get("", "label")
                    .map_err(|e| AppError::Database(format!("label decode: {e}")))?,
                key_prefix: row
                    .try_get("", "key_prefix")
                    .map_err(|e| AppError::Database(format!("key_prefix decode: {e}")))?,
                key_hash,
                scopes,
                expires_at: row
                    .try_get("", "expires_at")
                    .map_err(|e| AppError::Database(format!("expires_at decode: {e}")))?,
                last_used_at: row
                    .try_get("", "last_used_at")
                    .map_err(|e| AppError::Database(format!("last_used_at decode: {e}")))?,
                revoked_at: row
                    .try_get("", "revoked_at")
                    .map_err(|e| AppError::Database(format!("revoked_at decode: {e}")))?,
                created_at: row
                    .try_get("", "created_at")
                    .map_err(|e| AppError::Database(format!("created_at decode: {e}")))?,
            });
        }
        Ok(out)
    }

    /// Update throttled `last_used_at` on an API key.
    pub async fn touch_api_key_last_used(&self, key_id: Uuid, now: DateTime<Utc>) -> AppResult<()> {
        let stmt = Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "UPDATE operator_api_keys SET last_used_at = $2 WHERE key_id = $1",
            [key_id.into(), now.into()],
        );
        self.db
            .conn()
            .execute_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("touch_api_key_last_used failed: {e}")))?;
        Ok(())
    }

    /// Mark an API key revoked.
    pub async fn revoke_api_key(&self, key_id: Uuid, now: DateTime<Utc>) -> AppResult<()> {
        let stmt = Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "UPDATE operator_api_keys SET revoked_at = $2 WHERE key_id = $1",
            [key_id.into(), now.into()],
        );
        self.db
            .conn()
            .execute_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("revoke_api_key failed: {e}")))?;
        Ok(())
    }

    /// Append a redacted event to immutable `auth_security_events`.
    pub async fn append_security_event(&self, ev: &AuthSecurityAudit) -> AppResult<()> {
        let ip = normalize_ip(&ev.ip_addr);
        let stmt = Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "INSERT INTO auth_security_events (operator_id, event_type, ip_addr, detail_redacted, created_at) \
             VALUES ($1, $2, CAST($3 AS INET), $4, $5)",
            [
                ev.operator_id.into(),
                ev.event_type.clone().into(),
                ip.into(),
                ev.detail_redacted.clone().into(),
                ev.created_at.into(),
            ],
        );
        self.db
            .conn()
            .execute_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("append_security_event failed: {e}")))?;
        Ok(())
    }

    /// Load recent redacted security audit events and category counts (`01.7`).
    pub async fn query_security_events(
        &self,
        limit: u64,
    ) -> AppResult<(Vec<AuthSecurityAudit>, SecurityEventCounts)> {
        let safe_limit = i64::try_from(limit.clamp(1, 500)).unwrap_or(100);
        let stmt = Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "SELECT operator_id, event_type, COALESCE(host(ip_addr), '127.0.0.1') AS ip_str, \
                    detail_redacted, created_at \
             FROM auth_security_events \
             ORDER BY created_at DESC \
             LIMIT $1",
            [safe_limit.into()],
        );
        let rows = self
            .db
            .conn()
            .query_all_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("query_security_events failed: {e}")))?;
        let mut events = Vec::with_capacity(rows.len());
        for row in rows {
            events.push(AuthSecurityAudit {
                operator_id: row
                    .try_get("", "operator_id")
                    .map_err(|e| AppError::Database(format!("operator_id decode: {e}")))?,
                event_type: row
                    .try_get("", "event_type")
                    .map_err(|e| AppError::Database(format!("event_type decode: {e}")))?,
                ip_addr: row
                    .try_get("", "ip_str")
                    .map_err(|e| AppError::Database(format!("ip_str decode: {e}")))?,
                detail_redacted: row
                    .try_get("", "detail_redacted")
                    .map_err(|e| AppError::Database(format!("detail_redacted decode: {e}")))?,
                created_at: row
                    .try_get("", "created_at")
                    .map_err(|e| AppError::Database(format!("created_at decode: {e}")))?,
            });
        }

        let cnt_stmt = Statement::from_string(
            DatabaseBackend::Postgres,
            "SELECT \
                 COUNT(*)::bigint AS total_cnt, \
                 COUNT(*) FILTER (WHERE event_type LIKE 'API_KEY_%')::bigint AS api_keys_cnt, \
                 COUNT(*) FILTER (WHERE event_type LIKE 'FAILED_%' OR event_type IN ('LOGIN_LOCKOUT_TRIGGERED','REFRESH_REUSE_FAMILY_REVOKED'))::bigint AS fail_cnt, \
                 COUNT(*) FILTER (WHERE event_type LIKE 'STEP_UP_TOTP_%' OR event_type LIKE 'PASSKEY_%' OR event_type IN ('PASSWORD_CHANGED','TOTP_REPAIRED','RECOVERY_CODES_REGENERATED'))::bigint AS step_up_cnt \
             FROM auth_security_events"
                .to_string(),
        );
        let counts = if let Some(cr) = self
            .db
            .conn()
            .query_one_raw(cnt_stmt)
            .await
            .map_err(|e| AppError::Database(format!("count security events failed: {e}")))?
        {
            let all: i64 = cr.try_get("", "total_cnt").unwrap_or(0);
            let api_keys: i64 = cr.try_get("", "api_keys_cnt").unwrap_or(0);
            let failed_lockouts: i64 = cr.try_get("", "fail_cnt").unwrap_or(0);
            let step_up: i64 = cr.try_get("", "step_up_cnt").unwrap_or(0);
            let sign_ins = (all - api_keys - failed_lockouts - step_up).max(0);
            SecurityEventCounts {
                all,
                sign_ins,
                step_up,
                failed_lockouts,
                api_keys,
            }
        } else {
            SecurityEventCounts::default()
        };

        Ok((events, counts))
    }

    /// Compute rolling 7-day failed logins & lockouts (`01.4` KPI tile).
    pub async fn seven_day_failure_stats(&self) -> AppResult<SevenDayAuthStats> {
        let stmt = Statement::from_string(
            DatabaseBackend::Postgres,
            "SELECT \
                 COUNT(*) FILTER (WHERE event_type LIKE 'FAILED_%')::bigint AS fails, \
                 COUNT(*) FILTER (WHERE event_type = 'LOGIN_LOCKOUT_TRIGGERED')::bigint AS locks \
             FROM auth_security_events \
             WHERE created_at >= NOW() - INTERVAL '7 days'"
                .to_string(),
        );
        let Some(row) = self
            .db
            .conn()
            .query_one_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("seven_day_failure_stats failed: {e}")))?
        else {
            return Ok(SevenDayAuthStats::default());
        };
        Ok(SevenDayAuthStats {
            failed_logins_7d: row.try_get("", "fails").unwrap_or(0),
            lockouts_7d: row.try_get("", "locks").unwrap_or(0),
        })
    }

    /// Fetch or initialize `ui_operator_preferences` bound to `operator_id`.
    pub async fn get_or_init_ui_preferences(
        &self,
        operator_id: Uuid,
    ) -> AppResult<DbUiPreferences> {
        let init_stmt = Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "INSERT INTO ui_operator_preferences (operator_id) VALUES ($1) \
             ON CONFLICT (operator_id) DO NOTHING",
            [operator_id.into()],
        );
        let _ = self.db.conn().execute_raw(init_stmt).await;

        let stmt = Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "SELECT operator_id, default_mode, ws_conflation_ms, p0_audio_siren_enabled, \
                    colorblind_palette, pinned_underlyings, updated_at \
             FROM ui_operator_preferences WHERE operator_id = $1 LIMIT 1",
            [operator_id.into()],
        );
        let row = self
            .db
            .conn()
            .query_one_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("get ui_operator_preferences failed: {e}")))?
            .ok_or_else(|| AppError::NotFound("ui_operator_preferences missing".to_string()))?;
        Ok(DbUiPreferences {
            operator_id: row
                .try_get("", "operator_id")
                .map_err(|e| AppError::Database(format!("pref operator_id decode: {e}")))?,
            default_mode: row
                .try_get("", "default_mode")
                .unwrap_or_else(|_| "PAPER".to_string()),
            ws_conflation_ms: row.try_get("", "ws_conflation_ms").unwrap_or(150),
            p0_audio_siren_enabled: row.try_get("", "p0_audio_siren_enabled").unwrap_or(true),
            colorblind_palette: row.try_get("", "colorblind_palette").unwrap_or(false),
            pinned_underlyings: row
                .try_get("", "pinned_underlyings")
                .unwrap_or_else(|_| vec!["NIFTY".to_string(), "BANKNIFTY".to_string()]),
            updated_at: row.try_get("", "updated_at").unwrap_or_else(|_| Utc::now()),
        })
    }

    /// Persist updated `ui_operator_preferences`.
    pub async fn upsert_ui_preferences(
        &self,
        pref: &DbUiPreferences,
    ) -> AppResult<DbUiPreferences> {
        let mode = if pref.default_mode.eq_ignore_ascii_case("LIVE") {
            "LIVE"
        } else {
            "PAPER"
        };
        let conflation = pref.ws_conflation_ms.clamp(50, 1000);
        let pinned_vals: Vec<Value> = pref
            .pinned_underlyings
            .iter()
            .take(50)
            .map(|s| Value::from(s.clone()))
            .collect();
        let stmt = Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "INSERT INTO ui_operator_preferences ( \
                 operator_id, default_mode, ws_conflation_ms, p0_audio_siren_enabled, \
                 colorblind_palette, pinned_underlyings, updated_at \
             ) VALUES ($1, $2, $3, $4, $5, $6, NOW()) \
             ON CONFLICT (operator_id) DO UPDATE SET \
                 default_mode = EXCLUDED.default_mode, \
                 ws_conflation_ms = EXCLUDED.ws_conflation_ms, \
                 p0_audio_siren_enabled = EXCLUDED.p0_audio_siren_enabled, \
                 colorblind_palette = EXCLUDED.colorblind_palette, \
                 pinned_underlyings = EXCLUDED.pinned_underlyings, \
                 updated_at = NOW()",
            [
                pref.operator_id.into(),
                mode.to_string().into(),
                conflation.into(),
                pref.p0_audio_siren_enabled.into(),
                pref.colorblind_palette.into(),
                Value::Array(
                    app_pools::sea_orm::sea_query::ArrayType::String,
                    Some(Box::new(pinned_vals)),
                ),
            ],
        );
        self.db
            .conn()
            .execute_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("upsert_ui_preferences failed: {e}")))?;
        self.get_or_init_ui_preferences(pref.operator_id).await
    }
}
