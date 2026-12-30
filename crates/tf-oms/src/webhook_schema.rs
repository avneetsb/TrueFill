//! Pure deterministic HMAC-SHA256 webhook signature verification and approval queue schemas
//! (`tf-p2-f1-t5`, `ARCH-01` pure crate — zero I/O or ambient clocks).

use hmac::{Hmac, KeyInit, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use subtle::ConstantTimeEq;
use tf_core::{InstrumentKey, OrderIntent, Price};

use crate::fsm::{OrderType, ProductType, Side};

type HmacSha256 = Hmac<Sha256>;

/// Maximum allowed clock skew for inbound OMS webhook timestamps (`±30 s`).
pub const MAX_WEBHOOK_REPLAY_WINDOW_SECS: i64 = 30;
/// Valkey `noeviction` deduplication retention for `X-TrueFill-Delivery-Id` (`600 s`).
pub const WEBHOOK_DEDUP_TTL_SECS: u64 = 600;

/// Inbound OMS broker/signal webhook payload.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OmsWebhookPayload {
    /// Target strategy identifier.
    pub strategy_id: u32,
    /// Canonical instrument key.
    pub instrument_key: InstrumentKey,
    /// Order side.
    pub side: Side,
    /// Order type.
    pub order_type: OrderType,
    /// Product code.
    pub product: ProductType,
    /// Order intent.
    pub intent: OrderIntent,
    /// Requested quantity.
    pub qty: u32,
    /// Limit price in `1e-4` INR.
    pub limit_price: Price,
}

/// Semi-Auto Action Center pending approval item.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingApprovalOrder {
    /// Order UUID string.
    pub order_id: String,
    /// Trading mode (`LIVE` or `PAPER`).
    pub mode: String,
    /// Strategy identifier.
    pub strategy_id: u32,
    /// Human-readable symbol label.
    pub symbol: String,
    /// Side (`BUY` or `SELL`).
    pub side: Side,
    /// Requested quantity.
    pub qty: u32,
    /// Limit price in `1e-4` INR.
    pub limit_price_1e4: i64,
    /// Order intent.
    pub intent: OrderIntent,
    /// Creation timestamp (UTC ns).
    pub created_ts_ns: i64,
    /// Current approval state (`PENDING_APPROVAL`, `APPROVED`, `REJECTED`).
    pub status: String,
}

/// Webhook authentication error classification.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum WebhookAuthError {
    /// Timestamp outside `±30 s` replay window.
    #[error("webhook timestamp outside ±30 s replay window")]
    TimestampOutsideWindow,
    /// HMAC-SHA256 hex digest mismatch or invalid format.
    #[error("invalid HMAC-SHA256 webhook signature")]
    InvalidSignature,
}

/// Compute lowercase hex HMAC-SHA256 signature over `"{timestamp_secs}.{raw_body}"`.
#[must_use]
pub fn sign_oms_webhook(secret: &[u8], timestamp_secs: i64, raw_body: &[u8]) -> String {
    let Ok(mut mac) = HmacSha256::new_from_slice(secret) else {
        return String::new();
    };
    mac.update(timestamp_secs.to_string().as_bytes());
    mac.update(b".");
    mac.update(raw_body);
    let bytes = mac.finalize().into_bytes();
    let mut hex = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use core::fmt::Write as _;
        let _ = write!(hex, "{b:02x}");
    }
    hex
}

/// Constant-time verification of `X-TrueFill-Signature` and `±30 s` `X-TrueFill-Timestamp`.
pub fn verify_oms_webhook_signature(
    secret: &[u8],
    timestamp_secs: i64,
    now_utc_secs: i64,
    raw_body: &[u8],
    provided_sig: &str,
) -> Result<(), WebhookAuthError> {
    if (now_utc_secs - timestamp_secs).abs() > MAX_WEBHOOK_REPLAY_WINDOW_SECS {
        return Err(WebhookAuthError::TimestampOutsideWindow);
    }
    let expected = sign_oms_webhook(secret, timestamp_secs, raw_body);
    let clean = provided_sig
        .trim()
        .strip_prefix("sha256=")
        .unwrap_or(provided_sig.trim());
    let matches: bool = !expected.is_empty() && clean.as_bytes().ct_eq(expected.as_bytes()).into();
    if !matches {
        return Err(WebhookAuthError::InvalidSignature);
    }
    Ok(())
}

/// Canonical `truefill-redis-safety` (`noeviction`) deduplication key for OMS webhooks.
#[must_use]
pub fn webhook_dedup_key(source_id: &str, delivery_id: &str) -> String {
    format!("tf:c02:webhook:seen:{source_id}:{delivery_id}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hmac_signature_and_replay_window_checks() {
        let secret_buf: Vec<u8> = (0_u8..32)
            .map(|i| i.wrapping_mul(7).wrapping_add(13))
            .collect();
        let secret = secret_buf.as_slice();
        let body = br#"{"strategy_id":1}"#;
        let ts = 1_798_600_000_i64;
        let sig = sign_oms_webhook(secret, ts, body);

        assert!(verify_oms_webhook_signature(secret, ts, ts + 15, body, &sig).is_ok());
        assert!(
            verify_oms_webhook_signature(secret, ts, ts + 15, body, &format!("sha256={sig}"))
                .is_ok()
        );
        assert_eq!(
            verify_oms_webhook_signature(secret, ts, ts + 31, body, &sig),
            Err(WebhookAuthError::TimestampOutsideWindow)
        );
        assert_eq!(
            verify_oms_webhook_signature(secret, ts, ts + 5, b"tampered", &sig),
            Err(WebhookAuthError::InvalidSignature)
        );
        assert_eq!(
            webhook_dedup_key("dhan", "deliv-1"),
            "tf:c02:webhook:seen:dhan:deliv-1"
        );
    }
}
