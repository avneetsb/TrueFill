//! `tf-cli auth` subcommands (`tf-p5-f1-t11`): local-host emergency recovery (`status`,
//! `sessions`, `revoke-all`, `unlock-account`, `reset-password`, `rotate-recovery`) wired
//! directly against PostgreSQL (`m0028` + `m0029`) and Valkey via `crates/app-pools`.
//! Strictly forbids accepting passwords or tokens as CLI positional/flag arguments (prevents
//! shell-history and `ps aux` leakage).

use std::io::{self, IsTerminal as _, Write as _};
use std::process::Command;

use app_auth::pg_store::AuthPgRepository;
use app_auth::session_store::AuthSecurityAudit;
use app_auth::totp_mfa::{
    Argon2Config, generate_recovery_codes, hash_password_blocking, validate_password_strength,
};
use app_cache::{CacheStore, PooledRedisCache};
use app_config::AppConfig;
use app_core::SecretString;
use app_pools::{DbPool, RedisPool};
use chrono::{DateTime, Utc};
use clap::Subcommand;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// `tf-cli auth` subcommands (zero password/token CLI flags by design).
#[derive(Debug, Clone, Subcommand, PartialEq, Eq)]
pub enum AuthSubcommand {
    /// Display singleton operator auth status and active lockout state.
    Status,
    /// List active operator sessions (redacted metadata only).
    Sessions,
    /// Revoke all active operator sessions across all devices immediately.
    RevokeAll {
        /// Optional audit reason logged to `auth_security_events`.
        #[arg(long, default_value = "cli_emergency_revoke_all")]
        reason: String,
    },
    /// Clear an active progressive brute-force lockout locally.
    UnlockAccount,
    /// Reset operator password via interactive non-echo TTY prompt (never accepts CLI flags).
    ResetPassword,
    /// Rotate the 10 one-time Argon2id recovery codes locally (printed once to stderr).
    RotateRecovery,
}

/// Redacted session summary entry for `tf-cli auth sessions` (zero token material).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RedactedSessionRow {
    /// Session UUID.
    pub session_id: Uuid,
    /// Rotation family UUID.
    pub family_id: Uuid,
    /// Friendly device label.
    pub device_label: String,
    /// Short browser/OS summary.
    pub user_agent_short: String,
    /// Client IP address.
    pub ip_addr: String,
    /// Whether the session is currently idle-locked.
    pub is_locked: bool,
    /// Last seen timestamp.
    pub last_seen_at: DateTime<Utc>,
    /// Absolute session expiry timestamp.
    pub expires_at: DateTime<Utc>,
}

/// Redacted JSON report returned by `tf-cli auth`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AuthCliReport {
    /// Subcommand executed.
    pub action: String,
    /// Redacted status (`OK`, `SETUP_REQUIRED`, `INTERACTIVE_TTY_REQUIRED`, etc.).
    pub status: String,
    /// Active session count (metadata only).
    pub active_sessions: usize,
    /// Whether account lockout is currently active.
    pub account_locked: bool,
    /// Optional list of redacted session metadata rows (only on `sessions`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sessions: Vec<RedactedSessionRow>,
    /// Human-readable guidance (zero secret material).
    pub message: String,
}

/// RAII guard restoring terminal echo via `/bin/stty echo` when leaving scope (zero `unsafe`).
struct SttyEchoGuard {
    active: bool,
}

impl SttyEchoGuard {
    fn disable_echo() -> Result<Self, String> {
        let status = Command::new("/bin/stty")
            .arg("-echo")
            .status()
            .map_err(|e| format!("failed to disable terminal echo via /bin/stty: {e}"))?;
        if !status.success() {
            return Err("stty -echo returned non-zero status".to_string());
        }
        Ok(Self { active: true })
    }
}

impl Drop for SttyEchoGuard {
    fn drop(&mut self) {
        if self.active {
            let _ = Command::new("/bin/stty").arg("echo").status();
        }
    }
}

fn validate_tty_for_password_reset(is_tty: bool) -> Result<(), String> {
    if !is_tty {
        return Err(
            "interactive TTY required for `tf-cli auth reset-password` (non-TTY stdin and --password flags are forbidden)"
                .to_string(),
        );
    }
    Ok(())
}

fn prompt_hidden_password(prompt: &str) -> Result<SecretString, String> {
    validate_tty_for_password_reset(io::stdin().is_terminal())?;
    let mut stderr = io::stderr();
    let _ = write!(stderr, "{prompt}");
    let _ = stderr.flush();
    let _guard = SttyEchoGuard::disable_echo()?;
    let mut buf = String::new();
    io::stdin()
        .read_line(&mut buf)
        .map_err(|e| format!("failed reading password from TTY: {e}"))?;
    drop(_guard);
    let _ = writeln!(stderr);
    let trimmed = buf.trim_end_matches(['\r', '\n']).to_string();
    Ok(SecretString::new(trimmed))
}

/// Execute `tf-cli auth` subcommands against live PostgreSQL + Valkey via `crates/app-pools`.
pub async fn execute_auth_command_live(
    sub: &AuthSubcommand,
    config: &AppConfig,
) -> Result<AuthCliReport, String> {
    let db = DbPool::connect(config)
        .await
        .map_err(|e| format!("postgres connect failed: {e}"))?;
    let repo = AuthPgRepository::new(db);
    let redis_cache: Option<PooledRedisCache> = RedisPool::connect(config)
        .ok()
        .map(|pool| PooledRedisCache::new(pool, "tf-cli".to_string()));
    let now = Utc::now();

    let owner = repo
        .load_owner()
        .await
        .map_err(|e| format!("failed loading owner account: {e}"))?;

    match sub {
        AuthSubcommand::Status => {
            let Some(acct) = owner else {
                return Ok(AuthCliReport {
                    action: "auth.status".to_string(),
                    status: "SETUP_REQUIRED".to_string(),
                    active_sessions: 0,
                    account_locked: false,
                    sessions: Vec::new(),
                    message:
                        "No owner account is enrolled yet. Complete first-time setup in the web UI."
                            .to_string(),
                });
            };
            let active = repo
                .load_active_sessions(&acct.username)
                .await
                .map_err(|e| format!("failed loading sessions: {e}"))?;
            let locked = acct.locked_until.is_some_and(|until| until > now);
            Ok(AuthCliReport {
                action: "auth.status".to_string(),
                status: "OK".to_string(),
                active_sessions: active.len(),
                account_locked: locked,
                sessions: Vec::new(),
                message: format!(
                    "Owner '{}' enrolled (idle_lock={}m, max_session={}h, failed_attempts={}, locked={}, totp_repair_needed={}).",
                    acct.username,
                    acct.idle_lock_minutes,
                    acct.max_session_hours,
                    acct.failed_login_count,
                    locked,
                    acct.needs_totp_repair
                ),
            })
        }
        AuthSubcommand::Sessions => {
            let owner_name = owner.as_ref().map_or("owner", |a| a.username.as_str());
            let active = repo
                .load_active_sessions(owner_name)
                .await
                .map_err(|e| format!("failed loading sessions: {e}"))?;
            let rows: Vec<RedactedSessionRow> = active
                .into_iter()
                .map(|s| RedactedSessionRow {
                    session_id: s.session_id,
                    family_id: s.family_id,
                    device_label: s.device_label,
                    user_agent_short: s.user_agent_short,
                    ip_addr: s.ip_addr,
                    is_locked: s.is_locked,
                    last_seen_at: s.last_seen_at,
                    expires_at: s.expires_at,
                })
                .collect();
            let count = rows.len();
            Ok(AuthCliReport {
                action: "auth.sessions".to_string(),
                status: "OK".to_string(),
                active_sessions: count,
                account_locked: false,
                sessions: rows,
                message: format!(
                    "Listed {count} active operator session(s) (zero token material exposed)."
                ),
            })
        }
        AuthSubcommand::RevokeAll { reason } => {
            let owner_name = owner.as_ref().map_or("owner", |a| a.username.as_str());
            let active = repo
                .load_active_sessions(owner_name)
                .await
                .map_err(|e| format!("failed loading sessions: {e}"))?;
            let revoked = repo
                .revoke_all(reason, now)
                .await
                .map_err(|e| format!("failed revoking sessions in postgres: {e}"))?;
            if let Some(cache) = &redis_cache {
                for s in &active {
                    let _ = cache
                        .set_raw(&format!("auth:revoked:{}", s.session_id), "1", 86_400)
                        .await;
                }
            }
            let _ = repo
                .append_security_event(&AuthSecurityAudit {
                    event_type: "CLI_REVOKE_ALL".to_string(),
                    operator_id: owner.as_ref().map(|a| a.operator_id),
                    ip_addr: "127.0.0.1".to_string(),
                    detail_redacted: format!("revoked={revoked} reason={reason}"),
                    created_at: now,
                })
                .await;
            Ok(AuthCliReport {
                action: "auth.revoke-all".to_string(),
                status: "OK".to_string(),
                active_sessions: 0,
                account_locked: owner
                    .as_ref()
                    .is_some_and(|a| a.locked_until.is_some_and(|u| u > now)),
                sessions: Vec::new(),
                message: format!(
                    "Revoked {revoked} active session(s) and updated Valkey revocation cache (reason={reason})."
                ),
            })
        }
        AuthSubcommand::UnlockAccount => {
            let Some(acct) = owner else {
                return Err("no owner account enrolled yet".to_string());
            };
            repo.update_lockout_state(acct.operator_id, 0, None)
                .await
                .map_err(|e| format!("failed clearing lockout in postgres: {e}"))?;
            if let Some(cache) = &redis_cache {
                let _ = cache.del("auth:lockout:ip:127.0.0.1").await;
                let _ = cache.del("auth:lockout:ip:::1").await;
            }
            let _ = repo
                .append_security_event(&AuthSecurityAudit {
                    event_type: "CLI_UNLOCK_ACCOUNT".to_string(),
                    operator_id: Some(acct.operator_id),
                    ip_addr: "127.0.0.1".to_string(),
                    detail_redacted: "cleared_lockout_and_failed_counter".to_string(),
                    created_at: now,
                })
                .await;
            Ok(AuthCliReport {
                action: "auth.unlock-account".to_string(),
                status: "OK".to_string(),
                active_sessions: repo
                    .load_active_sessions(&acct.username)
                    .await
                    .map(|v| v.len())
                    .unwrap_or(0),
                account_locked: false,
                sessions: Vec::new(),
                message:
                    "Cleared brute-force lockout counters in PostgreSQL and local Valkey keys."
                        .to_string(),
            })
        }
        AuthSubcommand::ResetPassword => {
            let Some(acct) = owner else {
                return Err("no owner account enrolled yet".to_string());
            };
            validate_tty_for_password_reset(io::stdin().is_terminal())?;
            let pw1 = prompt_hidden_password(
                "Enter new master password (min 12 chars, upper/lower/digit): ",
            )?;
            let pw2 = prompt_hidden_password("Confirm new master password: ")?;
            if pw1.expose() != pw2.expose() {
                return Err("passwords do not match".to_string());
            }
            validate_password_strength(pw1.expose()).map_err(|e| e.to_string())?;
            let phc = hash_password_blocking(pw1, Argon2Config::default())
                .await
                .map_err(|e| format!("argon2id hash failed: {e}"))?;
            repo.update_password_phc(acct.operator_id, &phc)
                .await
                .map_err(|e| format!("failed updating password in postgres: {e}"))?;
            let active = repo
                .load_active_sessions(&acct.username)
                .await
                .unwrap_or_default();
            let revoked = repo
                .revoke_all("cli_password_reset", now)
                .await
                .map_err(|e| format!("failed revoking sessions after reset: {e}"))?;
            if let Some(cache) = &redis_cache {
                for s in &active {
                    let _ = cache
                        .set_raw(&format!("auth:revoked:{}", s.session_id), "1", 86_400)
                        .await;
                }
            }
            let _ = repo.update_lockout_state(acct.operator_id, 0, None).await;
            let _ = repo
                .append_security_event(&AuthSecurityAudit {
                    event_type: "CLI_PASSWORD_RESET".to_string(),
                    operator_id: Some(acct.operator_id),
                    ip_addr: "127.0.0.1".to_string(),
                    detail_redacted: format!("revoked_sessions={revoked}"),
                    created_at: now,
                })
                .await;
            Ok(AuthCliReport {
                action: "auth.reset-password".to_string(),
                status: "OK".to_string(),
                active_sessions: 0,
                account_locked: false,
                sessions: Vec::new(),
                message: format!(
                    "Master password updated with Argon2id and {revoked} active session(s) revoked."
                ),
            })
        }
        AuthSubcommand::RotateRecovery => {
            let Some(acct) = owner else {
                return Err("no owner account enrolled yet".to_string());
            };
            let (plain_codes, records) = generate_recovery_codes(Argon2Config::default())
                .await
                .map_err(|e| format!("failed generating recovery codes: {e}"))?;
            repo.replace_recovery_codes(acct.operator_id, &records)
                .await
                .map_err(|e| format!("failed saving recovery codes: {e}"))?;
            let _ = repo
                .append_security_event(&AuthSecurityAudit {
                    event_type: "CLI_RECOVERY_ROTATED".to_string(),
                    operator_id: Some(acct.operator_id),
                    ip_addr: "127.0.0.1".to_string(),
                    detail_redacted: format!("count={}", plain_codes.len()),
                    created_at: now,
                })
                .await;
            // Print one-time plaintext codes strictly to stderr so stdout JSON stays redacted.
            let mut stderr = io::stderr();
            let _ = writeln!(
                stderr,
                "NEW RECOVERY CODES (save offline now — displayed once only):"
            );
            for (idx, code) in plain_codes.iter().enumerate() {
                let _ = writeln!(stderr, "  {:2}. {code}", idx + 1);
            }
            let _ = stderr.flush();
            Ok(AuthCliReport {
                action: "auth.rotate-recovery".to_string(),
                status: "OK".to_string(),
                active_sessions: repo
                    .load_active_sessions(&acct.username)
                    .await
                    .map(|v| v.len())
                    .unwrap_or(0),
                account_locked: false,
                sessions: Vec::new(),
                message: format!(
                    "Rotated {} single-use Argon2id recovery codes (printed once to stderr; omitted from JSON).",
                    plain_codes.len()
                ),
            })
        }
    }
}

/// Unit tests.
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
pub mod tests {
    use super::*;
    use crate::{TfCli, TfCommand};
    use clap::Parser;

    #[test]
    fn cli_parses_auth_subcommands_rejects_password_flag_and_requires_tty_for_reset() {
        let parsed = TfCli::try_parse_from(["tf-cli", "auth", "status"]).unwrap();
        let TfCommand::Auth { sub } = parsed.command else {
            panic!("expected Auth subcommand");
        };
        assert_eq!(sub, AuthSubcommand::Status);

        assert!(TfCli::try_parse_from(["tf-cli", "auth", "sessions"]).is_ok());
        assert!(TfCli::try_parse_from(["tf-cli", "auth", "unlock-account"]).is_ok());
        assert!(TfCli::try_parse_from(["tf-cli", "auth", "rotate-recovery"]).is_ok());
        assert!(
            TfCli::try_parse_from(["tf-cli", "auth", "revoke-all", "--reason", "lost_laptop"])
                .is_ok()
        );

        // Passing --password or --token flags MUST be rejected by clap so secrets never enter shell history!
        assert!(
            TfCli::try_parse_from(["tf-cli", "auth", "reset-password", "--password", "secret"])
                .is_err()
        );
        assert!(
            TfCli::try_parse_from(["tf-cli", "auth", "reset-password", "--token", "abc"]).is_err()
        );

        // Non-TTY stdin must fail closed on reset-password.
        let err = validate_tty_for_password_reset(false).unwrap_err();
        assert!(err.contains("interactive TTY required"));
        assert!(validate_tty_for_password_reset(true).is_ok());

        let report = AuthCliReport {
            action: "auth.revoke-all".to_string(),
            status: "OK".to_string(),
            active_sessions: 0,
            account_locked: false,
            sessions: Vec::new(),
            message: "ok".to_string(),
        };
        let json = serde_json::to_string(&report).unwrap();
        assert!(json.contains("\"action\":\"auth.revoke-all\""));
        assert!(!json.contains("password"));
    }
}
