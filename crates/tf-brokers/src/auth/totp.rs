//! RFC 6238 SHA-1 TOTP generator (`totp-rs 6.0.0`) with `< 3 s` step-boundary sleep guard
//! (`TF_BROKER_TOTP_MIN_REMAINING_SEC`) and `SecretString` (`ZeroizeOnDrop`) wrapping.

use app_core::SecretString;
use async_trait::async_trait;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use thiserror::Error;
use totp_rs::{Algorithm, Builder as TotpBuilder, Secret as TotpSecret};

/// Default minimum remaining seconds in the 30-second TOTP window before sleeping (`3 s`).
pub const DEFAULT_TOTP_MIN_REMAINING_SEC: u64 = 3;

/// Standard RFC 6238 TOTP time step in seconds (`30 s`).
pub const TOTP_PERIOD_SECS: u64 = 30;

/// Errors returned by RFC 6238 TOTP decoding or generation.
#[derive(Debug, Error)]
pub enum TotpError {
    /// Provided Base32 seed contained invalid characters or empty payload.
    #[error("invalid Base32 TOTP seed")]
    InvalidBase32Seed,
    /// Underlying `totp-rs` builder rejected parameters.
    #[error("totp generation failed: {0}")]
    BuildFailed(String),
    /// System clock fell before UNIX epoch.
    #[error("system clock precedes UNIX epoch")]
    ClockBeforeEpoch,
}

/// Injectable UTC clock and async sleeper for deterministic boundary-guard unit testing.
#[async_trait]
pub trait TotpClock: Send + Sync {
    /// Current UTC timestamp in whole seconds since UNIX epoch.
    fn now_utc_secs(&self) -> Result<u64, TotpError>;
    /// Sleep asynchronously for `duration`.
    async fn sleep(&self, duration: Duration);
}

/// Production wall-clock implementation backed by `SystemTime` and `tokio::time::sleep`.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemTotpClock;

#[async_trait]
impl TotpClock for SystemTotpClock {
    fn now_utc_secs(&self) -> Result<u64, TotpError> {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .map_err(|_| TotpError::ClockBeforeEpoch)
    }

    async fn sleep(&self, duration: Duration) {
        tokio::time::sleep(duration).await;
    }
}

/// Pure-Rust RFC 4648 Base32 decoder (case-insensitive, ignores spaces/hyphens/`=` padding).
pub fn decode_base32_seed(encoded: &SecretString) -> Result<Vec<u8>, TotpError> {
    let mut out = Vec::new();
    let mut buffer: u32 = 0;
    let mut bits_left: u8 = 0;

    for b in encoded.expose().bytes() {
        if matches!(b, b' ' | b'-' | b'=' | b'\r' | b'\n' | b'\t') {
            continue;
        }
        let val: u32 = match b {
            b'A'..=b'Z' => u32::from(b - b'A'),
            b'a'..=b'z' => u32::from(b - b'a'),
            b'2'..=b'7' => u32::from(b - b'2' + 26),
            _ => return Err(TotpError::InvalidBase32Seed),
        };
        buffer = (buffer << 5) | val;
        bits_left += 5;
        if bits_left >= 8 {
            bits_left -= 8;
            out.push(((buffer >> bits_left) & 0xFF) as u8);
        }
    }

    if out.is_empty() {
        return Err(TotpError::InvalidBase32Seed);
    }
    Ok(out)
}

/// Compute a deterministic RFC 6238 SHA-1 TOTP code of `digits` (`6` or `8`) from raw secret bytes
/// at exact UNIX timestamp `utc_sec`, returning the OTP wrapped in [`SecretString`].
pub fn generate_totp_at_raw(
    raw_secret: &[u8],
    utc_sec: u64,
    digits: u8,
) -> Result<SecretString, TotpError> {
    if raw_secret.is_empty() {
        return Err(TotpError::InvalidBase32Seed);
    }
    let totp = TotpBuilder::new()
        .with_algorithm(Algorithm::SHA1)
        .with_digits(digits)
        .with_skew(0)
        .with_secret(TotpSecret::new(raw_secret.to_vec().into_boxed_slice()))
        .build()
        .map_err(|e| TotpError::BuildFailed(e.to_string()))?;
    let code = totp.generate(utc_sec).to_string();
    Ok(SecretString::new(code))
}

/// Compute a 6-digit RFC 6238 SHA-1 TOTP from a Base32-encoded [`SecretString`] seed at `utc_sec`.
pub fn generate_totp_at_base32(
    seed_base32: &SecretString,
    utc_sec: u64,
) -> Result<SecretString, TotpError> {
    let raw = decode_base32_seed(seed_base32)?;
    generate_totp_at_raw(&raw, utc_sec, 6)
}

/// Compute the sleep duration required if fewer than `min_remaining_sec` remain in the current
/// 30-second TOTP step (`rem = 30 - (utc_sec % 30)`).
///
/// Returns `Some(Duration::from_secs(rem + 1))` when `rem < min_remaining_sec`, else `None`.
#[must_use]
pub const fn boundary_sleep_needed(utc_sec: u64, min_remaining_sec: u64) -> Option<Duration> {
    let clamped_min = if min_remaining_sec < 1 {
        1
    } else if min_remaining_sec > 10 {
        10
    } else {
        min_remaining_sec
    };
    let rem = TOTP_PERIOD_SECS - (utc_sec % TOTP_PERIOD_SECS);
    if rem < clamped_min {
        Some(Duration::from_secs(rem + 1))
    } else {
        None
    }
}

/// Generate a fresh 6-digit RFC 6238 OTP respecting the `< 3 s` step-boundary sleep guard so the
/// code never expires in flight across `:29/:30` or `:59/:00`.
pub async fn generate_totp_with_boundary_guard(
    seed_base32: &SecretString,
    clock: &dyn TotpClock,
    min_remaining_sec: u64,
) -> Result<(SecretString, bool), TotpError> {
    let mut now = clock.now_utc_secs()?;
    let mut slept = false;
    if let Some(delay) = boundary_sleep_needed(now, min_remaining_sec) {
        clock.sleep(delay).await;
        now = clock.now_utc_secs()?;
        slept = true;
    }
    let otp = generate_totp_at_base32(seed_base32, now)?;
    Ok((otp, slept))
}
