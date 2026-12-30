//! Automated Incident-to-Drill WAL Sanitizer (`tf-p2-f12-t11`, promoting `RFC-C20-02` into v1).
//!
//! Reads a production `oms_execution_incident_log` + WAL slice, scrubs all secrets/PANs/tokens
//! via `app_notify::scrubber::SecretScrubber`, pseudonymizes account IDs and broker order IDs
//! deterministically via `blake3::derive_key` so relational references remain intact for C09
//! replay, verifies zero raw PII substrings survive, and writes a deterministic loopback
//! replay bundle (`fixtures/regressions/<date>_<kind>.tfwl`).

use std::fs;
use std::path::{Path, PathBuf};

use app_notify::scrubber::SecretScrubber;
use serde::{Deserialize, Serialize};
use tf_kernel::event::KernelEvent;
use tf_kernel::wal::{WalScanOutcome, encode_wal_frame, scan_and_recover_wal};

/// Raw production incident record + WAL event slice submitted for regression sanitization.
#[derive(Clone, Debug)]
pub struct RawIncidentBundle {
    /// Civil date (`YYYYMMDD`, e.g. `"20261230"`).
    pub trade_date: String,
    /// Incident kind slug (e.g. `"slippage_circuit"`, `"disaster_sl_race"`).
    pub incident_kind: String,
    /// Sensitive account identifier to pseudonymize.
    pub raw_account_id: String,
    /// Sensitive broker order IDs to pseudonymize.
    pub raw_broker_order_ids: Vec<String>,
    /// Raw diagnostic log lines possibly containing API keys, JWTs, Vault tokens, or PANs.
    pub raw_log_lines: Vec<String>,
    /// Exact C09 WAL events from the incident window.
    pub wal_events: Vec<KernelEvent>,
}

/// Sanitized deterministic regression bundle guaranteed free of PII and secrets.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SanitizedRegressionManifest {
    /// Civil date string.
    pub trade_date: String,
    /// Incident kind slug.
    pub incident_kind: String,
    /// Keyed BLAKE3 pseudonym for `raw_account_id` (preserves relational identity across orders).
    pub account_pseudonym: String,
    /// Deterministic mapping count of pseudonymized broker order IDs.
    pub pseudonymized_order_ids: Vec<String>,
    /// Scrubbed diagnostic lines (`SecretScrubber`).
    pub scrubbed_logs: Vec<String>,
    /// Encoded `TFWL` WAL frame count.
    pub wal_frame_count: usize,
    /// BLAKE3 digest of the emitted `.tfwl` file.
    pub wal_blake3_hex: String,
}

/// Deterministically pseudonymize an identifier via `blake3::derive_key` so relational joins
/// stay intact across legs/orders while zero raw identifiers survive.
#[must_use]
pub fn pseudonymize_identifier(salt_material: &[u8], namespace: &str, raw_value: &str) -> String {
    let key = blake3::derive_key("truefill-c20-wal-sanitizer-v1", salt_material);
    let mut h = blake3::Hasher::new_keyed(&key);
    h.update(namespace.as_bytes());
    h.update(b":");
    h.update(raw_value.as_bytes());
    let hex = h.finalize().to_hex();
    format!("{namespace}_{}", &hex[..16])
}

/// Sanitize a [`RawIncidentBundle`], verify zero forbidden PII/secret substrings survive,
/// and write `<out_dir>/<date>_<kind>.tfwl` + `.json` manifest.
pub fn sanitize_incident_to_regression_fixture(
    bundle: &RawIncidentBundle,
    salt_material: &[u8],
    out_dir: &Path,
    forbidden_pii_substrings: &[&str],
) -> Result<(PathBuf, SanitizedRegressionManifest), String> {
    let account_pseudonym = pseudonymize_identifier(salt_material, "acct", &bundle.raw_account_id);
    let pseudonymized_order_ids: Vec<String> = bundle
        .raw_broker_order_ids
        .iter()
        .map(|oid| pseudonymize_identifier(salt_material, "ord", oid))
        .collect();

    let mut scrubbed_logs = Vec::with_capacity(bundle.raw_log_lines.len());
    for line in &bundle.raw_log_lines {
        let mut s = SecretScrubber::scrub(line).as_str().to_string();
        if !bundle.raw_account_id.is_empty() {
            s = s.replace(&bundle.raw_account_id, &account_pseudonym);
        }
        for (raw_oid, pseudo_oid) in bundle
            .raw_broker_order_ids
            .iter()
            .zip(pseudonymized_order_ids.iter())
        {
            if !raw_oid.is_empty() {
                s = s.replace(raw_oid, pseudo_oid);
            }
        }
        scrubbed_logs.push(s);
    }

    // Encode scrubbed TFWL binary WAL frames.
    let mut wal_bytes = Vec::new();
    for ev in &bundle.wal_events {
        let clean_ev = sanitize_kernel_event(
            ev,
            salt_material,
            &bundle.raw_account_id,
            &account_pseudonym,
        );
        let frame = encode_wal_frame(&clean_ev, false, None).map_err(|e| e.to_string())?;
        wal_bytes.extend_from_slice(&frame);
    }

    // Roundtrip check that the encoded TFWL stream decodes with zero bitrot.
    match scan_and_recover_wal(&wal_bytes) {
        WalScanOutcome::Clean { frames, .. } if frames.len() == bundle.wal_events.len() => {}
        other => return Err(format!("wal verify failed: {other:?}")),
    }

    // Strict zero-PII leak verification across both logs and binary WAL bytes.
    let wal_lossy = String::from_utf8_lossy(&wal_bytes);
    for forbidden in forbidden_pii_substrings {
        if forbidden.is_empty() {
            continue;
        }
        if scrubbed_logs.iter().any(|l| l.contains(forbidden)) || wal_lossy.contains(forbidden) {
            return Err(
                "PII leak detected after sanitization: forbidden substring survived".to_string(),
            );
        }
    }

    let wal_blake3_hex = blake3::hash(&wal_bytes).to_hex().to_string();
    let manifest = SanitizedRegressionManifest {
        trade_date: bundle.trade_date.clone(),
        incident_kind: bundle.incident_kind.clone(),
        account_pseudonym,
        pseudonymized_order_ids,
        scrubbed_logs,
        wal_frame_count: bundle.wal_events.len(),
        wal_blake3_hex,
    };

    fs::create_dir_all(out_dir)
        .map_err(|e| format!("failed to create {}: {e}", out_dir.display()))?;
    let safe_kind: String = bundle
        .incident_kind
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    let tfwl_path = out_dir.join(format!("{}_{}.tfwl", bundle.trade_date, safe_kind));
    let manifest_path = out_dir.join(format!("{}_{}.manifest.json", bundle.trade_date, safe_kind));
    fs::write(&tfwl_path, &wal_bytes).map_err(|e| e.to_string())?;
    let m_json = serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?;
    fs::write(&manifest_path, m_json).map_err(|e| e.to_string())?;

    Ok((tfwl_path, manifest))
}

fn sanitize_kernel_event(
    ev: &KernelEvent,
    salt_material: &[u8],
    raw_account: &str,
    account_pseudo: &str,
) -> KernelEvent {
    match ev {
        KernelEvent::Timer {
            ts_ns,
            seq_id,
            timer_kind,
        } => {
            let scrubbed = SecretScrubber::scrub(timer_kind)
                .as_str()
                .replace(raw_account, account_pseudo);
            KernelEvent::Timer {
                ts_ns: *ts_ns,
                seq_id: *seq_id,
                timer_kind: scrubbed,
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
            client_order_tag: pseudonymize_identifier(salt_material, "tag", client_order_tag),
            accepted: *accepted,
            reason_code: reason_code.as_ref().map(|r| {
                SecretScrubber::scrub(r)
                    .as_str()
                    .replace(raw_account, account_pseudo)
            }),
        },
        other => other.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tf_core::{BrokerId, InstrumentKey, OrderIntent, Paise, Price};
    use tf_oms::fsm::Side;
    use uuid::Uuid;

    #[test]
    fn sanitizes_incident_wal_preserving_relational_pseudonyms_with_zero_pii_leaks() {
        let salt = format!("regression-salt-{}", std::process::id());
        let raw_pan = "ABCDE1234F";
        let raw_secret = "kite_live_secret_88776655";
        let raw_acct = "ZERODHA_CLIENT_XY9012";
        let raw_oid = "261230000198765";

        let bundle = RawIncidentBundle {
            trade_date: "20261230".to_string(),
            incident_kind: "DISASTER_SL_RACE".to_string(),
            raw_account_id: raw_acct.to_string(),
            raw_broker_order_ids: vec![raw_oid.to_string()],
            raw_log_lines: vec![
                format!("acct={raw_acct} oid={raw_oid} api_secret={raw_secret} pan {raw_pan}"),
                format!("followup on oid={raw_oid} for {raw_acct}"),
            ],
            wal_events: vec![
                KernelEvent::Timer {
                    ts_ns: 1_000_000,
                    seq_id: 1,
                    timer_kind: format!("RECON acct={raw_acct} pan={raw_pan}"),
                },
                KernelEvent::OrderAckReject {
                    ts_ns: 1_500_000,
                    seq_id: 2,
                    broker_id: BrokerId::Zerodha,
                    instrument_key: InstrumentKey(42),
                    client_order_tag: "BRK-FILL-SECRET-01".to_string(),
                    accepted: true,
                    reason_code: Some(format!("acct={raw_acct}")),
                },
                KernelEvent::Fill {
                    ts_ns: 2_000_000,
                    seq_id: 3,
                    strategy_slot: 1,
                    broker_id: BrokerId::Zerodha,
                    instrument_key: InstrumentKey(42),
                    side: Side::Buy,
                    qty: 75,
                    fill_price: Price(2_000_000),
                    intent: OrderIntent::Opening,
                    charges_paise: Paise(120),
                },
            ],
        };

        let out_dir = std::env::temp_dir().join(format!("tf-san-{}", Uuid::now_v7().simple()));
        let (tfwl_path, manifest) = sanitize_incident_to_regression_fixture(
            &bundle,
            salt.as_bytes(),
            &out_dir,
            &[raw_pan, raw_secret, raw_acct, raw_oid, "BRK-FILL-SECRET-01"],
        )
        .expect("sanitize");

        assert!(tfwl_path.exists());
        assert_eq!(manifest.wal_frame_count, 3);
        // Relational consistency: same account/order pseudonym appears identically across both log lines!
        assert!(manifest.scrubbed_logs[0].contains(&manifest.account_pseudonym));
        assert!(manifest.scrubbed_logs[1].contains(&manifest.account_pseudonym));
        assert!(manifest.scrubbed_logs[0].contains(&manifest.pseudonymized_order_ids[0]));
        assert!(manifest.scrubbed_logs[1].contains(&manifest.pseudonymized_order_ids[0]));
        assert!(manifest.scrubbed_logs[0].contains("[REDACTED:SECRET]"));
        assert!(manifest.scrubbed_logs[0].contains("[REDACTED:PAN]"));
        let _ = fs::remove_dir_all(&out_dir);
    }
}
