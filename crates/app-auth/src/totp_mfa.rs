//! Vault-independent Argon2id password hashing, `XChaCha20-Poly1305` TOTP secret encryption
//! (`ADR-C27-02`), RFC 6238 verification with monotonic `last_totp_step` anti-replay guard, and
//! 10 Argon2id-hashed single-use recovery codes (`tf-p5-f1-t04`).

use app_core::{AppError, AppResult, SecretString};
use argon2::{
    Algorithm, Argon2, Params, Version,
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString, rand_core::OsRng},
};
use chacha20poly1305::aead::{Aead, KeyInit as _};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use chrono::{DateTime, Utc};
use rand_core::RngCore as _;
use totp_rs::{Algorithm as TotpAlgo, Builder as TotpBuilder, Secret as TotpSecret, Totp};
use uuid::Uuid;
use zeroize::{Zeroize, Zeroizing};

/// Nonce size for `XChaCha20-Poly1305` envelopes (24 bytes).
pub const XCHACHA_NONCE_BYTES: usize = 24;
/// Envelope format prefix byte tag.
const ENVELOPE_MAGIC: &[u8; 4] = b"TFA1";
/// Number of one-time recovery codes generated per enrollment/regeneration.
pub const RECOVERY_CODE_COUNT: usize = 10;

/// Argon2id parameters (`m=65536 KiB, t=3, p=4` for production; configurable lower cost for fast unit tests).
#[derive(Debug, Clone, Copy)]
pub struct Argon2Config {
    /// Memory cost in KiB (`65536` = 64 MiB default).
    pub m_cost_kib: u32,
    /// Time iterations (`3` default).
    pub t_cost: u32,
    /// Parallelism lanes (`4` default).
    pub p_cost: u32,
}

impl Default for Argon2Config {
    fn default() -> Self {
        Self {
            m_cost_kib: 65_536,
            t_cost: 3,
            p_cost: 4,
        }
    }
}

impl Argon2Config {
    /// Fast parameters strictly for deterministic test suites.
    #[must_use]
    pub const fn fast_for_tests() -> Self {
        Self {
            m_cost_kib: 4_096,
            t_cost: 1,
            p_cost: 1,
        }
    }

    fn build_hasher(&self) -> AppResult<Argon2<'static>> {
        let params = Params::new(self.m_cost_kib, self.t_cost, self.p_cost, None)
            .map_err(|e| AppError::Internal(format!("argon2 params invalid: {e}")))?;
        Ok(Argon2::new(Algorithm::Argon2id, Version::V0x13, params))
    }
}

/// Stored recovery code entry (PHC hash only; zero plaintext stored).
#[derive(Debug, Clone)]
pub struct RecoveryCodeRecord {
    /// Unique code row ID.
    pub code_id: Uuid,
    /// Argon2id PHC string.
    pub code_phc: String,
    /// Timestamp when consumed (single-use).
    pub used_at: Option<DateTime<Utc>>,
}

/// Validate password policy (`>= 12` chars, upper, lower, digit).
pub fn validate_password_strength(password: &str) -> AppResult<()> {
    if password.chars().count() < 12 {
        return Err(AppError::Validation(
            "password must be at least 12 characters".to_string(),
        ));
    }
    let has_upper = password.chars().any(|c| c.is_ascii_uppercase());
    let has_lower = password.chars().any(|c| c.is_ascii_lowercase());
    let has_digit = password.chars().any(|c| c.is_ascii_digit());
    if !(has_upper && has_lower && has_digit) {
        return Err(AppError::Validation(
            "password must contain uppercase, lowercase, and numeric characters".to_string(),
        ));
    }
    Ok(())
}

/// Hash a password with Argon2id on Tokio's blocking thread pool (never blocks async workers).
pub async fn hash_password_blocking(
    password: SecretString,
    cfg: Argon2Config,
) -> AppResult<String> {
    validate_password_strength(password.expose())?;
    tokio::task::spawn_blocking(move || {
        let argon2 = cfg.build_hasher()?;
        let salt = SaltString::generate(&mut OsRng);
        argon2
            .hash_password(password.expose().as_bytes(), &salt)
            .map(|h| h.to_string())
            .map_err(|e| AppError::Internal(format!("argon2 hash failed: {e}")))
    })
    .await
    .map_err(|e| AppError::Internal(format!("argon2 blocking join error: {e}")))?
}

/// Verify a password against an Argon2id PHC hash on Tokio's blocking thread pool.
pub async fn verify_password_blocking(password: SecretString, phc_hash: String) -> AppResult<bool> {
    tokio::task::spawn_blocking(move || {
        let parsed = PasswordHash::new(&phc_hash)
            .map_err(|e| AppError::Internal(format!("invalid password hash format: {e}")))?;
        Ok(Argon2::default()
            .verify_password(password.expose().as_bytes(), &parsed)
            .is_ok())
    })
    .await
    .map_err(|e| AppError::Internal(format!("argon2 verify blocking join error: {e}")))?
}

/// Derive the 32-byte `XChaCha20-Poly1305` subkey for TOTP secret envelopes (`ADR-C27-02`).
fn derive_totp_aead_key(auth_signing_key: &SecretString) -> Zeroizing<[u8; 32]> {
    Zeroizing::new(blake3::derive_key(
        "truefill-c27-totp-aead-v1",
        auth_signing_key.expose().as_bytes(),
    ))
}

/// Encrypt raw TOTP secret bytes into `TFA1 || nonce(24B) || ciphertext+tag`.
pub fn encrypt_totp_secret(
    auth_signing_key: &SecretString,
    plaintext_secret: &[u8],
) -> AppResult<Vec<u8>> {
    if plaintext_secret.len() < 16 {
        return Err(AppError::Validation(
            "TOTP secret must be at least 16 bytes".to_string(),
        ));
    }
    let key = derive_totp_aead_key(auth_signing_key);
    let cipher = XChaCha20Poly1305::new(key.as_ref().into());
    let mut nonce_bytes = [0_u8; XCHACHA_NONCE_BYTES];
    OsRng.fill_bytes(&mut nonce_bytes);
    let nonce = XNonce::from_slice(&nonce_bytes);
    let ct = cipher
        .encrypt(nonce, plaintext_secret)
        .map_err(|_| AppError::Internal("TOTP AEAD encryption failed".to_string()))?;
    let mut out = Vec::with_capacity(ENVELOPE_MAGIC.len() + XCHACHA_NONCE_BYTES + ct.len());
    out.extend_from_slice(ENVELOPE_MAGIC);
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(&ct);
    Ok(out)
}

/// Decrypt a `TFA1` `XChaCha20-Poly1305` TOTP secret envelope into a zeroizing buffer.
pub fn decrypt_totp_secret(
    auth_signing_key: &SecretString,
    envelope: &[u8],
) -> AppResult<Zeroizing<Vec<u8>>> {
    let min_len = ENVELOPE_MAGIC.len() + XCHACHA_NONCE_BYTES + 16;
    if envelope.len() < min_len || &envelope[..4] != ENVELOPE_MAGIC {
        return Err(AppError::Validation(
            "invalid TOTP secret envelope".to_string(),
        ));
    }
    let key = derive_totp_aead_key(auth_signing_key);
    let cipher = XChaCha20Poly1305::new(key.as_ref().into());
    let nonce = XNonce::from_slice(&envelope[4..4 + XCHACHA_NONCE_BYTES]);
    let pt = cipher
        .decrypt(nonce, &envelope[4 + XCHACHA_NONCE_BYTES..])
        .map_err(|_| AppError::Unauthorized("TOTP envelope authentication failed".to_string()))?;
    Ok(Zeroizing::new(pt))
}

/// Generate a fresh 20-byte RFC 6238 TOTP secret, returning `(raw_bytes, base32_secret, otpauth_uri)`.
pub fn generate_totp_enrollment(
    username: &str,
) -> AppResult<(Zeroizing<Vec<u8>>, SecretString, SecretString)> {
    let mut raw = vec![0_u8; 20];
    OsRng.fill_bytes(&mut raw);
    let b32 = encode_rfc4648_base32(&raw);
    let uri = format!(
        "otpauth://totp/TrueFill:{username}?secret={b32}&issuer=TrueFill&algorithm=SHA1&digits=6&period=30"
    );
    Ok((
        Zeroizing::new(raw),
        SecretString::new(b32),
        SecretString::new(uri),
    ))
}

fn build_totp(secret_raw: &[u8]) -> AppResult<Totp> {
    TotpBuilder::new()
        .with_algorithm(TotpAlgo::SHA1)
        .with_digits(6)
        .with_skew(1)
        .with_secret(TotpSecret::new(secret_raw.to_vec().into_boxed_slice()))
        .build()
        .map_err(|e| AppError::Internal(format!("totp init failed: {e}")))
}

fn encode_rfc4648_base32(bytes: &[u8]) -> String {
    const TABLE: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    let mut out = String::with_capacity((bytes.len() * 8).div_ceil(5));
    let mut buf: u32 = 0;
    let mut bits: u32 = 0;
    for &b in bytes {
        buf = (buf << 8) | u32::from(b);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(TABLE[((buf >> bits) & 0x1F) as usize] as char);
        }
    }
    if bits > 0 {
        out.push(TABLE[((buf << (5 - bits)) & 0x1F) as usize] as char);
    }
    out
}

/// Verify a 6-digit RFC 6238 code against `totp_secret_enc` with `±1` step skew and strict
/// monotonic `last_totp_step` single-use replay prevention.
///
/// Returns the matched 30-second step (`new_last_step > last_totp_step`) on success.
pub fn verify_step_up_totp(
    auth_signing_key: &SecretString,
    totp_secret_enc: &[u8],
    username: &str,
    code: &str,
    last_totp_step: i64,
    now_unix_secs: u64,
) -> AppResult<i64> {
    let trimmed = code.trim();
    if trimmed.len() != 6 || !trimmed.bytes().all(|b| b.is_ascii_digit()) {
        return Err(AppError::Unauthorized(
            "invalid 6-digit TOTP code".to_string(),
        ));
    }
    let raw = decrypt_totp_secret(auth_signing_key, totp_secret_enc)?;
    let _ = username;
    let totp = build_totp(&raw)?;
    let current_step = (now_unix_secs / 30) as i64;
    for delta in [-1_i64, 0_i64, 1_i64] {
        let candidate_step = current_step + delta;
        if candidate_step < 0 {
            continue;
        }
        let ts = (candidate_step as u64) * 30;
        let expected = totp.generate(ts).to_string();
        if subtle_eq_str(&expected, trimmed) {
            if candidate_step <= last_totp_step {
                return Err(AppError::Unauthorized(
                    "TOTP code already used in this 30s window".to_string(),
                ));
            }
            return Ok(candidate_step);
        }
    }
    Err(AppError::Unauthorized("invalid TOTP code".to_string()))
}

/// Generate `RECOVERY_CODE_COUNT` (10) one-time `ABCD-EFGH-JKLM` recovery codes and their Argon2id hashes.
pub async fn generate_recovery_codes(
    cfg: Argon2Config,
) -> AppResult<(Vec<SecretString>, Vec<RecoveryCodeRecord>)> {
    tokio::task::spawn_blocking(move || {
        const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
        let argon2 = cfg.build_hasher()?;
        let mut plaintexts = Vec::with_capacity(RECOVERY_CODE_COUNT);
        let mut records = Vec::with_capacity(RECOVERY_CODE_COUNT);
        let mut rnd = [0_u8; 12];
        for _ in 0..RECOVERY_CODE_COUNT {
            OsRng.fill_bytes(&mut rnd);
            let mut raw = String::with_capacity(14);
            for (idx, b) in rnd.iter().enumerate() {
                if idx == 4 || idx == 8 {
                    raw.push('-');
                }
                let ch = ALPHABET[usize::from(*b) % ALPHABET.len()] as char;
                raw.push(ch);
            }
            let salt = SaltString::generate(&mut OsRng);
            let phc = argon2
                .hash_password(raw.as_bytes(), &salt)
                .map(|h| h.to_string())
                .map_err(|e| AppError::Internal(format!("recovery code hash failed: {e}")))?;
            plaintexts.push(SecretString::new(raw.clone()));
            raw.zeroize();
            records.push(RecoveryCodeRecord {
                code_id: Uuid::now_v7(),
                code_phc: phc,
                used_at: None,
            });
        }
        Ok((plaintexts, records))
    })
    .await
    .map_err(|e| AppError::Internal(format!("recovery code join error: {e}")))?
}

/// Verify and consume a single-use recovery code against `records`, returning the consumed `code_id`.
pub async fn consume_recovery_code(
    presented: SecretString,
    records: Vec<RecoveryCodeRecord>,
) -> AppResult<Uuid> {
    let normalized = presented.expose().trim().to_ascii_uppercase();
    tokio::task::spawn_blocking(move || {
        let mut norm = normalized;
        for rec in records {
            if rec.used_at.is_some() {
                continue;
            }
            if let Ok(parsed) = PasswordHash::new(&rec.code_phc)
                && Argon2::default()
                    .verify_password(norm.as_bytes(), &parsed)
                    .is_ok()
            {
                norm.zeroize();
                return Ok(rec.code_id);
            }
        }
        norm.zeroize();
        Err(AppError::Unauthorized(
            "invalid or already used recovery code".to_string(),
        ))
    })
    .await
    .map_err(|e| AppError::Internal(format!("recovery verify join error: {e}")))?
}

/// Decode a Base32 TOTP secret cleanly into zeroizing raw bytes.
pub fn decode_base32_secret(b32: &str) -> AppResult<Zeroizing<Vec<u8>>> {
    let cleaned: String = b32
        .chars()
        .filter(|c| !c.is_ascii_whitespace() && *c != '-')
        .collect::<String>()
        .to_ascii_uppercase();
    let secret = TotpSecret::try_from_base32(&cleaned)
        .map_err(|e| AppError::Validation(format!("invalid Base32 TOTP seed: {e}")))?;
    Ok(Zeroizing::new(secret.as_bytes().to_vec()))
}

fn subtle_eq_str(a: &str, b: &str) -> bool {
    use subtle::ConstantTimeEq as _;
    a.len() == b.len() && bool::from(a.as_bytes().ct_eq(b.as_bytes()))
}

/// Unit tests.
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
pub mod tests {
    use super::*;

    #[tokio::test]
    async fn argon2_aead_totp_replay_guard_and_recovery_codes() {
        let master = SecretString::new("vault-independent-auth-signing-key-32b");
        let cfg = Argon2Config::fast_for_tests();

        // Weak password rejected
        assert!(
            hash_password_blocking(SecretString::new("short1A"), cfg)
                .await
                .is_err()
        );
        let phc = hash_password_blocking(SecretString::new("TrueFill#2026Strong"), cfg)
            .await
            .unwrap();
        assert!(phc.starts_with("$argon2id$"));
        assert!(
            verify_password_blocking(SecretString::new("TrueFill#2026Strong"), phc.clone())
                .await
                .unwrap()
        );
        assert!(
            !verify_password_blocking(SecretString::new("WrongPass#2026Strong"), phc)
                .await
                .unwrap()
        );

        // TOTP AEAD envelope roundtrip + tamper rejection
        let (raw, _b32, _uri) = generate_totp_enrollment("owner").unwrap();
        let enc = encrypt_totp_secret(&master, &raw).unwrap();
        let dec = decrypt_totp_secret(&master, &enc).unwrap();
        assert_eq!(raw.as_slice(), dec.as_slice());

        let mut tampered = enc.clone();
        let last = tampered.len() - 1;
        tampered[last] ^= 0xFF;
        assert!(decrypt_totp_secret(&master, &tampered).is_err());

        // RFC 6238 verify + ±1 skew + monotonic replay guard
        let totp = build_totp(&raw).unwrap();
        let now_ts: u64 = 1_767_139_200; // step = 58_904_640
        let code_now = totp.generate(now_ts).to_string();
        let step1 = verify_step_up_totp(&master, &enc, "owner", &code_now, 0, now_ts).unwrap();
        assert_eq!(step1, (now_ts / 30) as i64);

        // Replaying the exact same 6-digit code in the same 30s window is blocked!
        assert!(verify_step_up_totp(&master, &enc, "owner", &code_now, step1, now_ts).is_err());

        // +1 step skew succeeds and advances step monotonically
        let code_next = totp.generate(now_ts + 30).to_string();
        let step2 = verify_step_up_totp(&master, &enc, "owner", &code_next, step1, now_ts).unwrap();
        assert_eq!(step2, step1 + 1);

        // Single-use recovery codes (10 generated, consume once, replay blocked)
        let (plain_codes, mut recs) = generate_recovery_codes(cfg).await.unwrap();
        assert_eq!(plain_codes.len(), 10);
        assert_eq!(recs.len(), 10);
        let used_id = consume_recovery_code(plain_codes[0].clone(), recs.clone())
            .await
            .unwrap();
        recs.iter_mut()
            .find(|r| r.code_id == used_id)
            .unwrap()
            .used_at = Some(Utc::now());
        assert!(
            consume_recovery_code(plain_codes[0].clone(), recs)
                .await
                .is_err()
        );
    }
}
