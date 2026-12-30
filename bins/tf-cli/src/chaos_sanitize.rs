//! `tf-cli chaos sanitize-incident`: scrubs secrets/PII from a `TFWL` incident WAL slice
//! using `app-notify::SecretScrubber` + keyed BLAKE3 pseudonymization with ZERO `tf-chaos`
//! production binary dependency (`tf-p2-f12-t11`, `ARCH-03`).

use std::fs;
use std::path::PathBuf;

use app_notify::scrubber::SecretScrubber;
use clap::Subcommand;
use serde::{Deserialize, Serialize};
use tf_kernel::event::KernelEvent;
use tf_kernel::wal::{WalScanOutcome, encode_wal_frame, scan_and_recover_wal};

/// Subcommands under `tf-cli chaos`.
#[derive(Clone, Debug, Subcommand)]
pub enum ChaosSubcommand {
    /// Scrub PII/secrets from a `.tfwl` incident WAL segment and emit a deterministic regression fixture.
    SanitizeIncident {
        /// Path to source `.tfwl` binary WAL file.
        #[arg(long)]
        wal: PathBuf,
        /// Output directory for sanitized `.tfwl` + `.manifest.json`.
        #[arg(long)]
        out_dir: PathBuf,
        /// Incident slug (e.g. `disaster_sl_race`).
        #[arg(long, default_value = "incident")]
        incident_kind: String,
        /// Optional raw broker account ID to pseudonymize consistently.
        #[arg(long)]
        account_id: Option<String>,
    },
}

/// Output summary emitted by `tf-cli chaos sanitize-incident`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SanitizeIncidentReport {
    /// Output sanitized `.tfwl` path.
    pub tfwl_path: String,
    /// Output manifest path.
    pub manifest_path: String,
    /// Number of WAL frames sanitized and roundtrip-verified.
    pub wal_frame_count: usize,
    /// BLAKE3 hex digest of the emitted `.tfwl` fixture.
    pub wal_blake3_hex: String,
    /// Optional keyed pseudonym for `account_id`.
    pub account_pseudonym: Option<String>,
}

fn pseudonymize(salt: &[u8], namespace: &str, raw: &str) -> String {
    let key = blake3::derive_key("truefill-cli-wal-sanitizer-v1", salt);
    let mut hasher = blake3::Hasher::new_keyed(&key);
    hasher.update(namespace.as_bytes());
    hasher.update(b":");
    hasher.update(raw.as_bytes());
    let hex = hasher.finalize().to_hex();
    format!("{namespace}_{}", &hex[..16])
}

/// Execute `tf-cli chaos` subcommand without depending on `tf-chaos` (`ARCH-03`).
pub fn execute_chaos_command(sub: &ChaosSubcommand) -> Result<SanitizeIncidentReport, String> {
    match sub {
        ChaosSubcommand::SanitizeIncident {
            wal,
            out_dir,
            incident_kind,
            account_id,
        } => {
            let raw_bytes =
                fs::read(wal).map_err(|e| format!("failed to read WAL {}: {e}", wal.display()))?;
            let frames = match scan_and_recover_wal(&raw_bytes) {
                WalScanOutcome::Clean { frames, .. }
                | WalScanOutcome::TruncateTail { frames, .. } => frames,
                WalScanOutcome::HaltedMismatch { detail, .. } => {
                    return Err(format!("refusing to sanitize corrupt WAL: {detail}"));
                }
            };

            let salt = blake3::hash(&raw_bytes);
            let acct_pseudo = account_id
                .as_deref()
                .filter(|s| !s.is_empty())
                .map(|a| pseudonymize(salt.as_bytes(), "acct", a));

            let mut out_bytes = Vec::new();
            for frame in &frames {
                let scrubbed_ev = match &frame.event {
                    KernelEvent::Timer {
                        ts_ns,
                        seq_id,
                        timer_kind,
                    } => {
                        let mut s = SecretScrubber::scrub(timer_kind).as_str().to_string();
                        if let (Some(raw_a), Some(p_a)) =
                            (account_id.as_deref(), acct_pseudo.as_deref())
                        {
                            s = s.replace(raw_a, p_a);
                        }
                        KernelEvent::Timer {
                            ts_ns: *ts_ns,
                            seq_id: *seq_id,
                            timer_kind: s,
                        }
                    }
                    KernelEvent::OrderAckReject {
                        ts_ns,
                        seq_id,
                        broker_id,
                        instrument_key,
                        client_order_tag,
                        accepted,
                        reason_code,
                    } => KernelEvent::OrderAckReject {
                        ts_ns: *ts_ns,
                        seq_id: *seq_id,
                        broker_id: *broker_id,
                        instrument_key: *instrument_key,
                        client_order_tag: pseudonymize(salt.as_bytes(), "tag", client_order_tag),
                        accepted: *accepted,
                        reason_code: reason_code.as_ref().map(|r| {
                            let mut s = SecretScrubber::scrub(r).as_str().to_string();
                            if let (Some(raw_a), Some(p_a)) =
                                (account_id.as_deref(), acct_pseudo.as_deref())
                            {
                                s = s.replace(raw_a, p_a);
                            }
                            s
                        }),
                    },
                    other => other.clone(),
                };
                let encoded =
                    encode_wal_frame(&scrubbed_ev, false, None).map_err(|e| e.to_string())?;
                out_bytes.extend_from_slice(&encoded);
            }

            if !matches!(
                scan_and_recover_wal(&out_bytes),
                WalScanOutcome::Clean { frames: ref f, .. } if f.len() == frames.len()
            ) {
                return Err("sanitized WAL roundtrip verification failed".to_string());
            }

            fs::create_dir_all(out_dir)
                .map_err(|e| format!("failed creating {}: {e}", out_dir.display()))?;
            let safe_kind: String = incident_kind
                .chars()
                .map(|c| {
                    if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                        c.to_ascii_lowercase()
                    } else {
                        '_'
                    }
                })
                .collect();
            let tfwl_path = out_dir.join(format!("sanitized_{safe_kind}.tfwl"));
            let manifest_path = out_dir.join(format!("sanitized_{safe_kind}.manifest.json"));
            fs::write(&tfwl_path, &out_bytes).map_err(|e| e.to_string())?;

            let report = SanitizeIncidentReport {
                tfwl_path: tfwl_path.display().to_string(),
                manifest_path: manifest_path.display().to_string(),
                wal_frame_count: frames.len(),
                wal_blake3_hex: blake3::hash(&out_bytes).to_hex().to_string(),
                account_pseudonym: acct_pseudo,
            };
            let manifest_json = serde_json::to_vec_pretty(&report).map_err(|e| e.to_string())?;
            fs::write(&manifest_path, manifest_json).map_err(|e| e.to_string())?;
            Ok(report)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tf_core::{BrokerId, InstrumentKey};
    use uuid::Uuid;

    #[test]
    fn cli_sanitizes_incident_wal_without_tf_chaos_dep() {
        let dir = std::env::temp_dir().join(format!("tf-cli-san-{}", Uuid::now_v7().simple()));
        fs::create_dir_all(&dir).expect("mkdir");
        let in_wal = dir.join("incident.tfwl");

        let mut raw = Vec::new();
        let e1 = KernelEvent::Timer {
            ts_ns: 1_000,
            seq_id: 1,
            timer_kind: "PAN=ABCDE1234F acct=CLIENT_XY99".to_string(),
        };
        let e2 = KernelEvent::OrderAckReject {
            ts_ns: 2_000,
            seq_id: 2,
            broker_id: BrokerId::Dhan,
            instrument_key: InstrumentKey(7),
            client_order_tag: "RAW-TAG-SECRET".to_string(),
            accepted: false,
            reason_code: Some("api_secret=live_99887766 CLIENT_XY99".to_string()),
        };
        raw.extend_from_slice(&encode_wal_frame(&e1, false, None).expect("e1"));
        raw.extend_from_slice(&encode_wal_frame(&e2, false, None).expect("e2"));
        fs::write(&in_wal, &raw).expect("write");

        let out_dir = dir.join("out");
        let report = execute_chaos_command(&ChaosSubcommand::SanitizeIncident {
            wal: in_wal,
            out_dir: out_dir.clone(),
            incident_kind: "slippage_spike".to_string(),
            account_id: Some("CLIENT_XY99".to_string()),
        })
        .expect("sanitize");

        assert_eq!(report.wal_frame_count, 2);
        let clean = fs::read(&report.tfwl_path).expect("read clean");
        let lossy = String::from_utf8_lossy(&clean);
        assert!(!lossy.contains("ABCDE1234F"));
        assert!(!lossy.contains("live_99887766"));
        assert!(!lossy.contains("CLIENT_XY99"));
        assert!(!lossy.contains("RAW-TAG-SECRET"));
        let _ = fs::remove_dir_all(&dir);
    }
}
