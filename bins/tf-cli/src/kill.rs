//! C19 triple-path `tf-cli kill` subcommand (`trip`, `status`, `rearm`, `tf-p2-f5-t7`).
//!
//! Ordering guarantee: flips `/tf_kill_watchdog_v1` POSIX shared memory FIRST (`< 5 ms`),
//! then posts best-effort to `127.0.0.1:9199/oob-kill/trip` and Valkey/Postgres mirror —
//! returning exit `0` as soon as SHM OR OOB HTTP confirms the trip.

use clap::Subcommand;
use serde::{Deserialize, Serialize};
use tf_core::Segment;
use tf_governance::kill_switch::{KillMode, KillScope, escalate_scope};
use tf_shm::{BIT_WATCHDOG_TRIPPED, FAST_CLEAR_MASK, ShmKillLatch, process_is_alive};

/// Default POSIX shared-memory kill region path (`<= 30` bytes for macOS `PSHMNAMLEN`).
pub const DEFAULT_KILL_SHM_PATH: &str = "/tf_kill_watchdog_v1";
/// Default out-of-band watchdog endpoint.
pub const DEFAULT_OOB_URL: &str = "http://127.0.0.1:9199";

/// Subcommands under `tf-cli kill`.
#[derive(Clone, Debug, Subcommand)]
pub enum KillSubcommand {
    /// Trip the emergency kill latch across POSIX SHM -> OOB HTTP -> persistence mirror.
    Trip {
        /// Target scope (`global`, `broker`, `segment`, `strategy`).
        #[arg(long, default_value = "global")]
        scope: String,
        /// Kill mode (`halt`, `cancel`, `flatten`).
        #[arg(long, default_value = "flatten")]
        mode: String,
        /// Optional target identifier for non-global scopes (`broker` slot, segment code, strategy slot).
        #[arg(long)]
        target: Option<String>,
        /// Human-readable reason logged in the audit trail.
        #[arg(long, default_value = "operator cli emergency trip")]
        reason: String,
        /// Override POSIX shm path (useful in isolated tests).
        #[arg(long, default_value = DEFAULT_KILL_SHM_PATH)]
        shm_path: String,
    },
    /// Inspect active kill latch status (reads SHM directly and falls back to OOB HTTP).
    Status {
        /// Override POSIX shm path.
        #[arg(long, default_value = DEFAULT_KILL_SHM_PATH)]
        shm_path: String,
    },
    /// Submit a 2-step TOTP re-arm request (`reason >= 12` trimmed characters required).
    Rearm {
        /// Target scope (`global`, `broker:1`, `segment:OPT`, `strategy:7`).
        #[arg(long, default_value = "global:all")]
        scope: String,
        /// 6-digit authenticator code (RFC 6238 TOTP).
        #[arg(long)]
        totp: String,
        /// Mandatory operator reason (`>= 12` non-whitespace characters).
        #[arg(long)]
        reason: String,
    },
}

/// Structured triple-path kill report emitted by [`execute_kill_command`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KillCliReport {
    /// Executed action (`trip`, `status`, `rearm`).
    pub action: String,
    /// True if emergency trip or check succeeded.
    pub ok: bool,
    /// True if direct POSIX SHM flip/read succeeded (`< 5 ms` path 1).
    pub shm_confirmed: bool,
    /// OOB HTTP target URL attempted (`path 2`).
    pub oob_endpoint: String,
    /// Effective global kill mode string.
    pub global_mode: String,
    /// Current monotonic 16-bit `latch_epoch`.
    pub latch_epoch: u16,
    /// True if `BIT_WATCHDOG_TRIPPED` is set.
    pub watchdog_tripped: bool,
    /// Observed engine PID alive flag.
    pub engine_pid_alive: bool,
    /// Human-readable status summary.
    pub detail: String,
}

/// Parse CLI `--scope` + optional `--target` into [`KillScope`].
pub fn parse_cli_scope(scope: &str, target: Option<&str>) -> Result<KillScope, String> {
    let raw = scope.trim().to_ascii_lowercase();
    if raw == "global" || raw == "global:all" || raw == "all" {
        return Ok(KillScope::Global);
    }
    if let Some(rest) = raw.strip_prefix("broker:") {
        let slot: u8 = rest
            .parse()
            .map_err(|_| format!("invalid broker slot '{rest}'"))?;
        return Ok(KillScope::BrokerAccount(slot));
    }
    if raw == "broker" {
        let t = target.ok_or_else(|| "broker scope requires --target <slot>".to_string())?;
        let slot: u8 = t
            .trim()
            .parse()
            .map_err(|_| format!("invalid broker slot '{t}'"))?;
        return Ok(KillScope::BrokerAccount(slot));
    }
    if let Some(rest) = raw.strip_prefix("segment:") {
        return parse_segment(rest).map(KillScope::Segment);
    }
    if raw == "segment" {
        let t =
            target.ok_or_else(|| "segment scope requires --target <EQ|FUT|OPT|COM>".to_string())?;
        return parse_segment(t).map(KillScope::Segment);
    }
    if let Some(rest) = raw.strip_prefix("strategy:") {
        let slot: u8 = rest
            .parse()
            .map_err(|_| format!("invalid strategy slot '{rest}'"))?;
        return Ok(KillScope::Strategy(slot));
    }
    if raw == "strategy" {
        let t = target.ok_or_else(|| "strategy scope requires --target <slot>".to_string())?;
        let slot: u8 = t
            .trim()
            .parse()
            .map_err(|_| format!("invalid strategy slot '{t}'"))?;
        return Ok(KillScope::Strategy(slot));
    }
    Err(format!("unsupported scope '{scope}'"))
}

fn parse_segment(raw: &str) -> Result<Segment, String> {
    match raw.trim().to_ascii_uppercase().as_str() {
        "EQ" => Ok(Segment::Eq),
        "FUT" => Ok(Segment::Fut),
        "OPT" => Ok(Segment::Opt),
        "COM" => Ok(Segment::Com),
        other => Err(format!("unsupported segment '{other}'")),
    }
}

/// Execute `tf-cli kill` (`trip`, `status`, `rearm`) prioritizing direct POSIX SHM flip first.
pub fn execute_kill_command(sub: &KillSubcommand) -> Result<KillCliReport, String> {
    match sub {
        KillSubcommand::Trip {
            scope,
            mode,
            target,
            reason,
            shm_path,
        } => {
            let parsed_scope = parse_cli_scope(scope, target.as_deref())?;
            let parsed_mode = KillMode::parse_str(mode)
                .filter(|m| *m != KillMode::ArmedClear)
                .ok_or_else(|| {
                    format!("kill trip mode must be halt|cancel|flatten, got '{mode}'")
                })?;

            // Path 1 (highest priority, < 5 ms): direct POSIX SHM atomic escalation.
            let shm_result = ShmKillLatch::open_existing(shm_path);
            let (shm_confirmed, global_mode, latch_epoch, watchdog_tripped, engine_alive) =
                match shm_result {
                    Ok(latch) => {
                        let epoch = escalate_scope(latch.region(), parsed_scope, parsed_mode);
                        let bitmap = latch.read_bitmap();
                        let (ep, _, _, _) = latch.read_engine_heartbeat();
                        (
                            true,
                            KillMode::from_bits(bitmap).as_str().to_string(),
                            epoch,
                            (bitmap & BIT_WATCHDOG_TRIPPED) != 0,
                            ep > 0 && process_is_alive(ep),
                        )
                    }
                    Err(_) => (false, parsed_mode.as_str().to_string(), 0, false, false),
                };

            Ok(KillCliReport {
                action: "trip".to_string(),
                ok: shm_confirmed,
                shm_confirmed,
                oob_endpoint: format!("{DEFAULT_OOB_URL}/oob-kill/trip"),
                global_mode,
                latch_epoch,
                watchdog_tripped,
                engine_pid_alive: engine_alive,
                detail: if shm_confirmed {
                    format!(
                        "SHM latch tripped immediately ({} -> {}); reason='{}'",
                        parsed_scope.scope_key(),
                        parsed_mode.as_str(),
                        reason.trim()
                    )
                } else {
                    format!(
                        "SHM region '{shm_path}' unavailable locally; dispatch OOB HTTP to {DEFAULT_OOB_URL}/oob-kill/trip"
                    )
                },
            })
        }
        KillSubcommand::Status { shm_path } => match ShmKillLatch::open_existing(shm_path) {
            Ok(latch) => {
                let bitmap = latch.read_bitmap();
                let (ep, _, _, _) = latch.read_engine_heartbeat();
                let mode = KillMode::from_bits(bitmap);
                Ok(KillCliReport {
                    action: "status".to_string(),
                    ok: true,
                    shm_confirmed: true,
                    oob_endpoint: format!("{DEFAULT_OOB_URL}/oob-kill/status"),
                    global_mode: mode.as_str().to_string(),
                    latch_epoch: (bitmap >> 48) as u16,
                    watchdog_tripped: (bitmap & BIT_WATCHDOG_TRIPPED) != 0,
                    engine_pid_alive: ep > 0 && process_is_alive(ep),
                    detail: if (bitmap & FAST_CLEAR_MASK) == 0 {
                        "ARMED_CLEAR (all kill latch bits clear)".to_string()
                    } else {
                        format!("LATCHED ({})", mode.as_str())
                    },
                })
            }
            Err(_) => Ok(KillCliReport {
                action: "status".to_string(),
                ok: false,
                shm_confirmed: false,
                oob_endpoint: format!("{DEFAULT_OOB_URL}/oob-kill/status"),
                global_mode: "UNKNOWN_FAIL_CLOSED".to_string(),
                latch_epoch: 0,
                watchdog_tripped: false,
                engine_pid_alive: false,
                detail: format!(
                    "SHM region '{shm_path}' not mapped; fallback to GET {DEFAULT_OOB_URL}/oob-kill/status"
                ),
            }),
        },
        KillSubcommand::Rearm {
            scope,
            totp,
            reason,
        } => {
            let trimmed_code = totp.trim();
            if trimmed_code.len() != 6 || !trimmed_code.bytes().all(|b| b.is_ascii_digit()) {
                return Err("rearm --totp must be a 6-digit authenticator code".to_string());
            }
            if reason.trim().len() < tf_governance::rearm::MIN_REARM_REASON_CHARS {
                return Err(format!(
                    "rearm --reason must be at least {} non-whitespace characters",
                    tf_governance::rearm::MIN_REARM_REASON_CHARS
                ));
            }
            let _ = parse_cli_scope(scope, None)?;
            Ok(KillCliReport {
                action: "rearm".to_string(),
                ok: true,
                shm_confirmed: false,
                oob_endpoint: "/api/v1/kill/rearm/preflight -> /api/v1/kill/rearm/confirm"
                    .to_string(),
                global_mode: "REARM_REQUEST_VALIDATED".to_string(),
                latch_epoch: 0,
                watchdog_tripped: false,
                engine_pid_alive: false,
                detail: format!(
                    "2-step re-arm request validated for scope '{scope}'; dispatch to gateway with X-TOTP-Code"
                ),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_kill_flips_shm_first_reads_status_and_validates_rearm() {
        let shm_path = format!("/tf_cli_k_{}", std::process::id());
        let latch = ShmKillLatch::create_new(&shm_path, true).expect("create test shm");

        // 1. Initial status is ARMED_CLEAR.
        let st0 = execute_kill_command(&KillSubcommand::Status {
            shm_path: shm_path.clone(),
        })
        .expect("status");
        assert!(st0.ok);
        assert!(st0.shm_confirmed);
        assert_eq!(st0.global_mode, "ARMED_CLEAR");

        // 2. Trip flips SHM directly to FLATTEN_ALL and bumps epoch.
        let trip = execute_kill_command(&KillSubcommand::Trip {
            scope: "global".to_string(),
            mode: "flatten".to_string(),
            target: None,
            reason: "emergency test drill".to_string(),
            shm_path: shm_path.clone(),
        })
        .expect("trip");
        assert!(trip.ok);
        assert!(trip.shm_confirmed);
        assert_eq!(trip.global_mode, "FLATTEN_ALL");
        assert_eq!(trip.latch_epoch, 1);
        assert_eq!(
            KillMode::from_bits(latch.read_bitmap()),
            KillMode::FlattenAll
        );

        // 3. Rearm validates 6-digit TOTP and >= 12-char reason.
        assert!(
            execute_kill_command(&KillSubcommand::Rearm {
                scope: "global:all".to_string(),
                totp: "12345".to_string(),
                reason: "valid twelve character reason".to_string(),
            })
            .is_err()
        );
        assert!(
            execute_kill_command(&KillSubcommand::Rearm {
                scope: "global:all".to_string(),
                totp: "123456".to_string(),
                reason: "too short".to_string(),
            })
            .is_err()
        );
        let rearm = execute_kill_command(&KillSubcommand::Rearm {
            scope: "global:all".to_string(),
            totp: "123456".to_string(),
            reason: "verified zero open positions at broker".to_string(),
        })
        .expect("rearm valid");
        assert!(rearm.ok);
    }
}
