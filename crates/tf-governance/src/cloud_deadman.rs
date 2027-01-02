//! Kill Switch External Cloud Dead-Man Heartbeat (`tf-p2-f12-t7`, promoting
//! into v1; `ARCH-01` pure deterministic payload builder/verifier).
//!
//! Emits strictly opaque signed heartbeats every `60 s` containing ONLY:
//! - `seq` (monotonic heartbeat sequence)
//! - `ts_ns` (UTC nanosecond timestamp)
//! - `host_id_hash_hex` (32-byte BLAKE3 hash of host identity)
//! - `mac_hex` (32-byte BLAKE3 keyed MAC derived via `blake3::derive_key`)
//!
//! Zero P&L, zero positions, zero orders, zero account identifiers, and zero secrets ever
//! leave the host. If the remote dead-man endpoint misses heartbeats for `> 180 s` (`3 min`),
//! it alerts the operator's phone externally even during total host power/ISP blackout.

use serde::{Deserialize, Serialize};

/// Canonical heartbeat emission cadence (`60 s`).
pub const CLOUD_DEADMAN_INTERVAL_NS: i64 = 60_000_000_000;
/// External phone-alert escalation timeout on missed heartbeats (`180 s = 3 min`).
pub const CLOUD_DEADMAN_ALERT_TIMEOUT_NS: i64 = 180_000_000_000;

/// Strictly opaque external dead-man heartbeat wire payload (zero P&L/positions/secrets).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CloudDeadmanHeartbeat {
    /// Protocol version (`1`).
    pub version: u8,
    /// Strictly monotonic heartbeat sequence number.
    pub seq: u64,
    /// UTC timestamp in nanoseconds.
    pub ts_ns: i64,
    /// BLAKE3 hex digest of the host identifier (opaque, non-reversible).
    pub host_id_hash_hex: String,
    /// BLAKE3 keyed authentication tag (`64` lowercase hex chars).
    pub mac_hex: String,
}

/// Pure deterministic dead-man liveness status evaluated by external monitor or local tracker.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DeadmanLivenessStatus {
    /// Last ack arrived within `<= 60 s`.
    Healthy,
    /// Missed at least 1 interval (`> 60 s && <= 180 s`); retry immediately.
    DegradedWarning,
    /// Missed `> 180 s` (`3 min`) — external phone alert (`P0`) triggered!
    BlackoutAlertP0,
}

/// Compute opaque host identity hash (`BLAKE3`).
#[must_use]
pub fn hash_opaque_host_id(host_id: &str) -> String {
    blake3::hash(host_id.as_bytes()).to_hex().to_string()
}

/// Compute deterministic BLAKE3 keyed MAC for a cloud dead-man heartbeat.
#[must_use]
pub fn compute_deadman_mac_hex(
    signing_secret_material: &[u8],
    version: u8,
    seq: u64,
    ts_ns: i64,
    host_id_hash_hex: &str,
) -> String {
    let key = blake3::derive_key(
        "truefill-kill-switch-cloud-deadman-v1",
        signing_secret_material,
    );
    let mut hasher = blake3::Hasher::new_keyed(&key);
    hasher.update(&[version]);
    hasher.update(&seq.to_le_bytes());
    hasher.update(&ts_ns.to_le_bytes());
    hasher.update(host_id_hash_hex.as_bytes());
    hasher.finalize().to_hex().to_string()
}

/// Build an opaque signed [`CloudDeadmanHeartbeat`] guaranteed free of P&L/positions/secrets.
#[must_use]
pub fn build_signed_heartbeat(
    signing_secret_material: &[u8],
    host_id: &str,
    seq: u64,
    ts_ns: i64,
) -> CloudDeadmanHeartbeat {
    let host_id_hash_hex = hash_opaque_host_id(host_id);
    let mac_hex =
        compute_deadman_mac_hex(signing_secret_material, 1, seq, ts_ns, &host_id_hash_hex);
    CloudDeadmanHeartbeat {
        version: 1,
        seq,
        ts_ns,
        host_id_hash_hex,
        mac_hex,
    }
}

/// Verify a [`CloudDeadmanHeartbeat`] tag in constant time (byte-by-byte XOR).
#[must_use]
pub fn verify_signed_heartbeat(signing_secret_material: &[u8], hb: &CloudDeadmanHeartbeat) -> bool {
    if hb.version != 1 {
        return false;
    }
    let expected = compute_deadman_mac_hex(
        signing_secret_material,
        hb.version,
        hb.seq,
        hb.ts_ns,
        &hb.host_id_hash_hex,
    );
    let a = expected.as_bytes();
    let b = hb.mac_hex.as_bytes();
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Pure deterministic state tracker for external cloud dead-man acks & 3-minute blackout detection.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CloudDeadmanTracker {
    /// Configured Envoy-proxied external dead-man URL (redacted path/token if any).
    pub endpoint_label: String,
    /// Last emitted sequence number.
    pub last_sent_seq: u64,
    /// Timestamp (UTC ns) of last successful HTTP 2xx ack from external dead-man URL.
    pub last_ack_ts_ns: i64,
    /// Consecutive failed emission attempts.
    pub consecutive_failures: u32,
}

impl CloudDeadmanTracker {
    /// Create a tracker initialized at `boot_ts_ns`.
    #[must_use]
    pub fn new(endpoint_label: impl Into<String>, boot_ts_ns: i64) -> Self {
        Self {
            endpoint_label: endpoint_label.into(),
            last_sent_seq: 0,
            last_ack_ts_ns: boot_ts_ns,
            consecutive_failures: 0,
        }
    }

    /// Returns `true` when the next `60 s` heartbeat is due at `now_ns`.
    #[must_use]
    pub const fn is_heartbeat_due(&self, now_ns: i64) -> bool {
        now_ns.saturating_sub(self.last_ack_ts_ns) >= CLOUD_DEADMAN_INTERVAL_NS
    }

    /// Record a successful HTTP 2xx ack from the external dead-man URL.
    pub fn record_ack(&mut self, seq: u64, ack_ts_ns: i64) {
        self.last_sent_seq = self.last_sent_seq.max(seq);
        self.last_ack_ts_ns = ack_ts_ns;
        self.consecutive_failures = 0;
    }

    /// Record a failed push (ISP outage / timeout / 5xx).
    pub fn record_failure(&mut self) {
        self.consecutive_failures = self.consecutive_failures.saturating_add(1);
    }

    /// Evaluate liveness status at `now_ns` (`> 180 s` -> `BlackoutAlertP0`).
    #[must_use]
    pub const fn evaluate_liveness(&self, now_ns: i64) -> DeadmanLivenessStatus {
        let elapsed = now_ns.saturating_sub(self.last_ack_ts_ns);
        if elapsed > CLOUD_DEADMAN_ALERT_TIMEOUT_NS {
            DeadmanLivenessStatus::BlackoutAlertP0
        } else if elapsed > CLOUD_DEADMAN_INTERVAL_NS || self.consecutive_failures > 0 {
            DeadmanLivenessStatus::DegradedWarning
        } else {
            DeadmanLivenessStatus::Healthy
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signs_opaque_heartbeat_verifies_mac_and_alerts_within_3_minutes_on_blackout() {
        let secret_seed = format!("openbao-deadman-seed-{}", std::process::id());
        let hb = build_signed_heartbeat(
            secret_seed.as_bytes(),
            "mac-studio-m4-ultra-01",
            1,
            1_000_000_000_000,
        );
        assert!(verify_signed_heartbeat(secret_seed.as_bytes(), &hb));

        // Ensure zero raw host ID, P&L, or position strings appear in serialized payload.
        let mut cbor_bytes = Vec::new();
        ciborium::into_writer(&hb, &mut cbor_bytes).expect("cbor");
        let payload_lossy = String::from_utf8_lossy(&cbor_bytes);
        assert!(!payload_lossy.contains("mac-studio-m4-ultra-01"));
        assert!(!payload_lossy.contains("pnl"));
        assert!(!payload_lossy.contains("position"));
        assert_eq!(hb.host_id_hash_hex.len(), 64);
        assert_eq!(hb.mac_hex.len(), 64);

        // Tampered seq fails verification immediately.
        let mut tampered = hb.clone();
        tampered.seq = 2;
        assert!(!verify_signed_heartbeat(secret_seed.as_bytes(), &tampered));

        // Liveness state transitions: Healthy (<=60s) -> Degraded (120s) -> BlackoutAlertP0 (>180s).
        let mut tracker =
            CloudDeadmanTracker::new("https://deadman.external/hb", 1_000_000_000_000);
        assert_eq!(
            tracker.evaluate_liveness(1_050_000_000_000),
            DeadmanLivenessStatus::Healthy
        );
        assert!(tracker.is_heartbeat_due(1_060_000_000_000));
        tracker.record_failure();
        assert_eq!(
            tracker.evaluate_liveness(1_120_000_000_000),
            DeadmanLivenessStatus::DegradedWarning
        );
        assert_eq!(
            tracker.evaluate_liveness(1_181_000_000_000),
            DeadmanLivenessStatus::BlackoutAlertP0
        );
        tracker.record_ack(2, 1_190_000_000_000);
        assert_eq!(
            tracker.evaluate_liveness(1_200_000_000_000),
            DeadmanLivenessStatus::Healthy
        );
    }
}
