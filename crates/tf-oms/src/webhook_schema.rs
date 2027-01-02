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

/// Semi-Auto Action Center pending approval item (`04.1`, `04.2`, `04.7`, `m0030`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingApprovalOrder {
    /// Order UUID string.
    pub order_id: String,
    /// Trading mode (`LIVE` or `PAPER`).
    pub mode: String,
    /// Strategy identifier.
    pub strategy_id: u32,
    /// Plain-English strategy name.
    pub strategy_name: String,
    /// Segment-locked broker ID (`1=Dhan`, `2=Zerodha`, `3=Fyers`, `255=Sim`).
    pub broker_id: u8,
    /// Plain-English broker display label (`Dhan · F&O`, `Zerodha · Stocks`, `Fyers · Commodities`).
    pub broker_label: String,
    /// Human-readable symbol label.
    pub symbol: String,
    /// Side (`BUY` or `SELL`).
    pub side: Side,
    /// Current effective quantity (may be lowered via reduce-only override).
    pub qty: u32,
    /// Original proposed quantity (hard upper ceiling for downward-only override).
    pub original_qty: u32,
    /// Exchange lot size increment (`1` for cash equity, lot size for F&O/MCX).
    pub lot_size: u32,
    /// Limit price in `1e-4` INR.
    pub limit_price_1e4: i64,
    /// Latest observed fresh price in `1e-4` INR (used on expired-card drift display).
    pub fresh_price_1e4: i64,
    /// Order intent.
    pub intent: OrderIntent,
    /// Estimated worst-case loss in exact paise.
    pub max_loss_paise: i64,
    /// Estimated maximum gain in exact paise.
    pub max_gain_paise: i64,
    /// Required margin/capital in exact paise.
    pub required_capital_paise: i64,
    /// Exchange auto stop-loss amount in exact paise.
    pub auto_stop_loss_paise: i64,
    /// Estimated fees + STT/CTT + taxes in exact paise.
    pub est_fees_stt_paise: i64,
    /// Estimated slippage in basis points.
    pub est_slippage_bps: u32,
    /// Plain-English break-even range (e.g. `"24,210 – 24,790"`).
    pub breakeven_range: String,
    /// Plain-English *"What this means in plain English"* summary.
    pub plain_explainer: String,
    /// Passed pre-trade safety checks count.
    pub safety_checks_passed: u8,
    /// Total pre-trade safety checks count.
    pub safety_checks_total: u8,
    /// Combined conviction percentage (`0..=100`).
    pub conviction_pct: u8,
    /// Per-card expiration TTL in seconds.
    pub ttl_secs: u64,
    /// Optional rejection/reduction note recorded by the operator.
    pub decision_reason: Option<String>,
    /// UTC timestamp in nanoseconds when decided.
    pub decided_at_ns: Option<i64>,
    /// Creation timestamp (UTC ns).
    pub created_ts_ns: i64,
    /// Current approval state (`PENDING_APPROVAL`, `APPROVED`, `REDUCED`, `REJECTED`, `EXPIRED`, `DISMISSED`).
    pub status: String,
}

/// Infer the required segment-locked broker (`Dhan=1`, `Zerodha=2`, `Fyers=3`) from a canonical symbol.
#[must_use]
pub fn infer_broker_for_symbol(symbol: &str) -> (u8, &'static str) {
    let up = symbol.trim().to_ascii_uppercase();
    if up.starts_with("MCX:")
        || up.contains(":COM:")
        || up.contains("CRUDE")
        || up.contains("GOLD")
        || up.contains("SILVER")
    {
        (3, "Fyers · Commodities")
    } else if up.starts_with("NFO:")
        || up.starts_with("BFO:")
        || up.contains(":OPT:")
        || up.contains(":FUT:")
    {
        (1, "Dhan · F&O")
    } else {
        (2, "Zerodha · Stocks")
    }
}

/// Enforce segment-locked broker routing on inbound webhooks (`04.2` mismatch defense).
///
/// Returns `Ok((broker_id, broker_label))` when the source matches the symbol's segment or is
/// segment-agnostic (e.g. `"tradingview"`). Returns `Err((reason, broker_rule_note))` on conflict.
pub fn validate_broker_segment_for_symbol(
    source_id: &str,
    symbol: &str,
) -> Result<(u8, &'static str), (&'static str, String)> {
    let (expected_id, expected_label) = infer_broker_for_symbol(symbol);
    let src = source_id.trim().to_ascii_lowercase();
    let requested = if src.contains("dhan") {
        Some((1_u8, "Dhan · F&O"))
    } else if src.contains("zerodha") || src.contains("kite") {
        Some((2_u8, "Zerodha · Stocks"))
    } else if src.contains("fyers") {
        Some((3_u8, "Fyers · Commodities"))
    } else {
        None
    };

    if let Some((req_id, req_label)) = requested
        && req_id != expected_id
    {
        let short_sym = symbol
            .split(':')
            .nth(1)
            .filter(|s| !s.is_empty())
            .unwrap_or(symbol);
        return Err((
            "wrong broker segment",
            format!("{short_sym} belongs on {expected_label}, not {req_label}"),
        ));
    }
    Ok((expected_id, expected_label))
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
    format!("tf:oms:webhook:seen:{source_id}:{delivery_id}")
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
            "tf:oms:webhook:seen:dhan:deliv-1"
        );
        assert_eq!(
            validate_broker_segment_for_symbol("dhan-signal", "NFO:NIFTY:OPT:20261231:24500:CE"),
            Ok((1, "Dhan · F&O"))
        );
        assert_eq!(
            validate_broker_segment_for_symbol("zerodha-oms", "NSE:RELIANCE:EQ:PERP:0:EQ"),
            Ok((2, "Zerodha · Stocks"))
        );
        assert_eq!(
            validate_broker_segment_for_symbol("fyers-mcx", "MCX:GOLDM:FUT:20260505:0:COM"),
            Ok((3, "Fyers · Commodities"))
        );
        assert!(validate_broker_segment_for_symbol("dhan-signal", "NSE:TCS:EQ:PERP:0:EQ").is_err());
    }
}
