//! Pure-Rust WebAuthn / FIDO2 passkey ceremony handler (`tf-p5-f1-t05`): zero `openssl-sys`,
//! pure RustCrypto ES256 (`p256 0.14`) and EdDSA (`ed25519-dalek`) COSE verification, ephemeral
//! 120-second single-use Valkey challenges, `UP + UV` enforcement, and monotonic `sign_count`
//! clone detection.

use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

use crate::pg_store::AuthPgRepository;
use app_cache::CacheStore;
use app_core::{AppError, AppResult};
use app_pools::DbPool;
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, Duration, Utc};
use p256::ecdsa::{
    Signature as P256Signature, VerifyingKey as P256VerifyingKey, signature::Verifier as _,
};
use rand_core::{OsRng, RngCore as _};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

/// Ephemeral challenge TTL (`120 s`).
pub const CHALLENGE_TTL_SECS: u64 = 120;
/// WebAuthn authenticatorData flag: User Present (`UP`, bit 0).
pub const FLAG_USER_PRESENT: u8 = 0x01;
/// WebAuthn authenticatorData flag: User Verified (`UV`, bit 2).
pub const FLAG_USER_VERIFIED: u8 = 0x04;

/// COSE algorithm identifiers supported by TrueFill's pure-Rust WebAuthn RP.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CoseAlg {
    /// ECDSA w/ SHA-256 over P-256 (COSE `-7`, Touch ID / YubiKey default).
    Es256,
    /// Ed25519 (COSE `-8`).
    EdDsa,
}

/// Persisted passkey credential record matching `operator_passkeys`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredPasskey {
    /// Raw WebAuthn credential ID bytes.
    pub credential_id: Vec<u8>,
    /// Owner operator UUID.
    pub operator_id: Uuid,
    /// User-chosen friendly label (e.g. "MacBook Pro Touch ID").
    pub label: String,
    /// CBOR-encoded COSE public key map (`kty`, `alg`, `crv`, `x`, `y`).
    pub cose_public_key: Vec<u8>,
    /// Monotonic signature counter for clone detection.
    pub sign_count: u32,
    /// Authenticator transport hints.
    pub transports: Vec<String>,
    /// Creation timestamp.
    pub created_at: DateTime<Utc>,
    /// Last successful login timestamp.
    pub last_used_at: Option<DateTime<Utc>>,
}

/// Redacted passkey summary safe for API responses.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PasskeySummary {
    /// Base64URL credential ID.
    pub credential_id_b64: String,
    /// Friendly passkey label.
    pub label: String,
    /// Transports list.
    pub transports: Vec<String>,
    /// Creation timestamp.
    pub created_at: DateTime<Utc>,
    /// Last used timestamp.
    pub last_used_at: Option<DateTime<Utc>>,
}

/// Ephemeral ceremony challenge stored in Valkey (`120 s` TTL, single-use).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PasskeyChallenge {
    /// Unique challenge handle ID.
    pub challenge_id: Uuid,
    /// Base64URL 32-byte random challenge.
    pub challenge_b64: String,
    /// Relying Party ID (e.g. `app.truefill.local`).
    pub rp_id: String,
    /// Ceremony kind (`webauthn.create` or `webauthn.get`).
    pub ceremony: String,
    /// Registered credential IDs (base64url) for `navigator.credentials.get` `allowCredentials`.
    #[serde(default)]
    pub allow_credentials: Vec<String>,
    /// Existing credential IDs (base64url) for `navigator.credentials.create` `excludeCredentials`.
    #[serde(default)]
    pub exclude_credentials: Vec<String>,
    /// Expiry timestamp.
    pub expires_at: DateTime<Utc>,
}

/// Registration finish payload submitted by browser/client.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FinishRegistrationRequest {
    /// Challenge ID from `start_registration`.
    pub challenge_id: Uuid,
    /// Friendly passkey label.
    pub label: String,
    /// Raw credential ID bytes (base64url).
    pub credential_id_b64: String,
    /// Raw UTF-8 `clientDataJSON` bytes (base64url).
    pub client_data_json_b64: String,
    /// Browser WebAuthn CBOR `attestationObject` bytes (base64url; contains `authData` + COSE key).
    #[serde(default)]
    pub attestation_object_b64: Option<String>,
    /// Optional raw WebAuthn `authenticatorData` bytes (base64url, >= 37 bytes; used when `attestation_object_b64` omitted).
    #[serde(default)]
    pub authenticator_data_b64: Option<String>,
    /// Optional CBOR-encoded COSE public key (base64url; used when `attestation_object_b64` omitted).
    #[serde(default)]
    pub cose_public_key_b64: Option<String>,
    /// Transport hints.
    #[serde(default)]
    pub transports: Vec<String>,
}

/// Authentication finish payload submitted by browser/client.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FinishAuthenticationRequest {
    /// Challenge ID from `start_authentication`.
    pub challenge_id: Uuid,
    /// Raw credential ID bytes (base64url).
    pub credential_id_b64: String,
    /// Raw UTF-8 `clientDataJSON` bytes (base64url).
    pub client_data_json_b64: String,
    /// Raw WebAuthn `authenticatorData` bytes (base64url, >= 37 bytes).
    pub authenticator_data_b64: String,
    /// Signature bytes over `authenticatorData || SHA-256(clientDataJSON)` (base64url; DER or fixed 64B for ES256, 64B for Ed25519).
    pub signature_b64: String,
}

#[derive(Debug, Deserialize)]
struct ClientDataJson {
    #[serde(rename = "type")]
    kind: String,
    challenge: String,
    origin: String,
}

/// Pure-Rust WebAuthn Relying Party ceremony coordinator.
#[derive(Clone)]
pub struct WebAuthnCeremony {
    rp_id: String,
    allowed_origins: Vec<String>,
    cache: Arc<dyn CacheStore>,
    db: Option<AuthPgRepository>,
    credentials: Arc<RwLock<BTreeMap<Vec<u8>, StoredPasskey>>>,
}

impl WebAuthnCeremony {
    /// Create a WebAuthn RP handler scoped to `rp_id` and `allowed_origins`.
    #[must_use]
    pub fn new(rp_id: String, allowed_origins: Vec<String>, cache: Arc<dyn CacheStore>) -> Self {
        Self {
            rp_id,
            allowed_origins,
            cache,
            db: None,
            credentials: Arc::new(RwLock::new(BTreeMap::new())),
        }
    }

    /// Attach durable PostgreSQL persistence (`operator_passkeys`).
    #[must_use]
    pub fn with_db(mut self, db: DbPool) -> Self {
        self.db = Some(AuthPgRepository::new(db));
        self
    }

    /// Hydrate registered passkeys from PostgreSQL on startup.
    pub async fn hydrate_from_db(&self) -> AppResult<usize> {
        let Some(db) = &self.db else {
            return Ok(0);
        };
        let keys = db.load_all_passkeys().await?;
        let count = keys.len();
        let mut guard = self
            .credentials
            .write()
            .map_err(|_| AppError::Internal("passkey lock poisoned".to_string()))?;
        guard.clear();
        for pk in keys {
            guard.insert(pk.credential_id.clone(), pk);
        }
        Ok(count)
    }

    /// Relying Party ID configured for this handler.
    #[must_use]
    pub fn rp_id(&self) -> &str {
        &self.rp_id
    }

    /// Start a passkey registration ceremony (`120 s` single-use challenge in Valkey).
    pub async fn start_registration(&self, now: DateTime<Utc>) -> AppResult<PasskeyChallenge> {
        let exclude = self.credential_ids_b64().unwrap_or_default();
        self.issue_challenge("webauthn.create", Vec::new(), exclude, now)
            .await
    }

    /// Finish passkey registration, validating origin, RP hash, `UP + UV`, and COSE public key
    /// (supports both real browser CBOR `attestationObject` and direct `authenticatorData` + COSE).
    pub async fn finish_registration(
        &self,
        operator_id: Uuid,
        req: &FinishRegistrationRequest,
        now: DateTime<Utc>,
    ) -> AppResult<StoredPasskey> {
        let chal = self.consume_challenge(req.challenge_id, now).await?;
        let client_bytes = b64_decode(&req.client_data_json_b64, "client_data_json")?;
        let cred_id_req = b64_decode(&req.credential_id_b64, "credential_id")?;

        let (auth_data, cred_id, cose_key) =
            if let Some(att_b64) = req.attestation_object_b64.as_deref() {
                let att_bytes = b64_decode(att_b64, "attestation_object")?;
                let (ad, cid, ck) = parse_attestation_object(&att_bytes)?;
                if cid != cred_id_req {
                    return Err(AppError::Unauthorized(
                        "credential_id mismatch with attestationObject".to_string(),
                    ));
                }
                (ad, cid, ck)
            } else {
                let ad_b64 = req.authenticator_data_b64.as_deref().ok_or_else(|| {
                    AppError::Validation(
                        "either attestation_object_b64 or authenticator_data_b64 is required"
                            .to_string(),
                    )
                })?;
                let ck_b64 = req.cose_public_key_b64.as_deref().ok_or_else(|| {
                    AppError::Validation(
                        "cose_public_key_b64 required when attestation_object_b64 is omitted"
                            .to_string(),
                    )
                })?;
                (
                    b64_decode(ad_b64, "authenticator_data")?,
                    cred_id_req,
                    b64_decode(ck_b64, "cose_public_key")?,
                )
            };

        self.verify_client_data(&client_bytes, &chal, "webauthn.create")?;
        let sign_count = self.verify_authenticator_data(&auth_data)?;
        let _ = parse_cose_public_key(&cose_key)?;

        let rec = StoredPasskey {
            credential_id: cred_id.clone(),
            operator_id,
            label: if req.label.trim().is_empty() {
                "Touch ID Passkey".to_string()
            } else {
                req.label.trim().to_string()
            },
            cose_public_key: cose_key,
            sign_count,
            transports: if req.transports.is_empty() {
                vec!["internal".to_string()]
            } else {
                req.transports.clone()
            },
            created_at: now,
            last_used_at: None,
        };
        if let Some(db) = &self.db {
            db.insert_passkey(&rec).await?;
        }
        let mut guard = self
            .credentials
            .write()
            .map_err(|_| AppError::Internal("passkey lock poisoned".to_string()))?;
        guard.insert(cred_id, rec.clone());
        Ok(rec)
    }

    /// Start a passwordless passkey login ceremony (`120 s` single-use challenge).
    pub async fn start_authentication(&self, now: DateTime<Utc>) -> AppResult<PasskeyChallenge> {
        let allow = self.credential_ids_b64().unwrap_or_default();
        self.issue_challenge("webauthn.get", allow, Vec::new(), now)
            .await
    }

    /// Finish passkey authentication: verifies challenge, origin, `UP + UV`, ES256/EdDSA signature,
    /// and strictly monotonic `sign_count` clone detection.
    pub async fn finish_authentication(
        &self,
        req: &FinishAuthenticationRequest,
        now: DateTime<Utc>,
    ) -> AppResult<Uuid> {
        let chal = self.consume_challenge(req.challenge_id, now).await?;
        let client_bytes = b64_decode(&req.client_data_json_b64, "client_data_json")?;
        let auth_data = b64_decode(&req.authenticator_data_b64, "authenticator_data")?;
        let cred_id = b64_decode(&req.credential_id_b64, "credential_id")?;
        let sig_bytes = b64_decode(&req.signature_b64, "signature")?;

        self.verify_client_data(&client_bytes, &chal, "webauthn.get")?;
        let new_sign_count = self.verify_authenticator_data(&auth_data)?;

        let stored = {
            let guard = self
                .credentials
                .read()
                .map_err(|_| AppError::Internal("passkey lock poisoned".to_string()))?;
            guard
                .get(&cred_id)
                .cloned()
                .ok_or_else(|| AppError::Unauthorized("unknown passkey credential".to_string()))?
        };

        // Clone detection: when either stored or incoming sign_count is non-zero, incoming MUST advance!
        if (stored.sign_count > 0 || new_sign_count > 0) && new_sign_count <= stored.sign_count {
            return Err(AppError::Unauthorized(
                "passkey sign_count regression detected (suspected cloned authenticator)"
                    .to_string(),
            ));
        }

        // Verify signature over authenticatorData || SHA-256(clientDataJSON)
        let client_hash = Sha256::digest(&client_bytes);
        let mut signed_msg = Vec::with_capacity(auth_data.len() + 32);
        signed_msg.extend_from_slice(&auth_data);
        signed_msg.extend_from_slice(&client_hash);

        let parsed_key = parse_cose_public_key(&stored.cose_public_key)?;
        verify_cose_signature(&parsed_key, &signed_msg, &sig_bytes)?;

        if let Some(db) = &self.db {
            db.update_passkey_usage(&cred_id, new_sign_count, now)
                .await?;
        }
        let mut guard = self
            .credentials
            .write()
            .map_err(|_| AppError::Internal("passkey lock poisoned".to_string()))?;
        if let Some(entry) = guard.get_mut(&cred_id) {
            entry.sign_count = new_sign_count;
            entry.last_used_at = Some(now);
        }
        Ok(stored.operator_id)
    }

    /// Delete a registered passkey by its Base64URL credential ID.
    pub async fn delete_passkey(&self, credential_id_b64: &str) -> AppResult<()> {
        let cred_id = b64_decode(credential_id_b64, "credential_id")?;
        if let Some(db) = &self.db {
            let removed = db.delete_passkey(&cred_id).await?;
            if removed == 0 {
                return Err(AppError::NotFound("passkey not found".to_string()));
            }
        }
        let mut guard = self
            .credentials
            .write()
            .map_err(|_| AppError::Internal("passkey lock poisoned".to_string()))?;
        if guard.remove(&cred_id).is_none() && self.db.is_none() {
            return Err(AppError::NotFound("passkey not found".to_string()));
        }
        Ok(())
    }

    fn credential_ids_b64(&self) -> AppResult<Vec<String>> {
        let guard = self
            .credentials
            .read()
            .map_err(|_| AppError::Internal("passkey lock poisoned".to_string()))?;
        Ok(guard.keys().map(|id| URL_SAFE_NO_PAD.encode(id)).collect())
    }

    /// List registered passkeys without exposing public key internals.
    pub fn list_passkeys(&self) -> AppResult<Vec<PasskeySummary>> {
        let guard = self
            .credentials
            .read()
            .map_err(|_| AppError::Internal("passkey lock poisoned".to_string()))?;
        Ok(guard
            .values()
            .map(|k| PasskeySummary {
                credential_id_b64: URL_SAFE_NO_PAD.encode(&k.credential_id),
                label: k.label.clone(),
                transports: k.transports.clone(),
                created_at: k.created_at,
                last_used_at: k.last_used_at,
            })
            .collect())
    }

    async fn issue_challenge(
        &self,
        ceremony: &str,
        allow_credentials: Vec<String>,
        exclude_credentials: Vec<String>,
        now: DateTime<Utc>,
    ) -> AppResult<PasskeyChallenge> {
        let challenge_id = Uuid::now_v7();
        let mut bytes = [0_u8; 32];
        OsRng.fill_bytes(&mut bytes);
        let chal = PasskeyChallenge {
            challenge_id,
            challenge_b64: URL_SAFE_NO_PAD.encode(bytes),
            rp_id: self.rp_id.clone(),
            ceremony: ceremony.to_string(),
            allow_credentials,
            exclude_credentials,
            expires_at: now + Duration::seconds(CHALLENGE_TTL_SECS as i64),
        };
        let key = format!("auth:webauthn:chal:{challenge_id}");
        let raw = serde_json::to_string(&chal)
            .map_err(|e| AppError::Internal(format!("serialize challenge failed: {e}")))?;
        self.cache.set_raw(&key, &raw, CHALLENGE_TTL_SECS).await?;
        Ok(chal)
    }

    async fn consume_challenge(
        &self,
        challenge_id: Uuid,
        now: DateTime<Utc>,
    ) -> AppResult<PasskeyChallenge> {
        let key = format!("auth:webauthn:chal:{challenge_id}");
        let Some(raw) = self.cache.get_raw(&key).await? else {
            return Err(AppError::Unauthorized(
                "passkey challenge missing, expired, or already consumed".to_string(),
            ));
        };
        self.cache.del(&key).await?;
        let chal: PasskeyChallenge = serde_json::from_str(&raw)
            .map_err(|_| AppError::Unauthorized("corrupt passkey challenge".to_string()))?;
        if now >= chal.expires_at {
            return Err(AppError::Unauthorized(
                "passkey challenge expired".to_string(),
            ));
        }
        Ok(chal)
    }

    fn verify_client_data(
        &self,
        client_bytes: &[u8],
        chal: &PasskeyChallenge,
        expected_type: &str,
    ) -> AppResult<()> {
        let parsed: ClientDataJson = serde_json::from_slice(client_bytes)
            .map_err(|_| AppError::Unauthorized("invalid clientDataJSON".to_string()))?;
        if parsed.kind != expected_type {
            return Err(AppError::Unauthorized(
                "WebAuthn ceremony type mismatch".to_string(),
            ));
        }
        if parsed.challenge != chal.challenge_b64 {
            return Err(AppError::Unauthorized(
                "WebAuthn challenge mismatch".to_string(),
            ));
        }
        if !self.allowed_origins.iter().any(|o| o == &parsed.origin) {
            return Err(AppError::Unauthorized(
                "WebAuthn origin not in allowlist".to_string(),
            ));
        }
        Ok(())
    }

    fn verify_authenticator_data(&self, auth_data: &[u8]) -> AppResult<u32> {
        if auth_data.len() < 37 {
            return Err(AppError::Unauthorized(
                "authenticatorData shorter than 37 bytes".to_string(),
            ));
        }
        let expected_rp_hash = Sha256::digest(self.rp_id.as_bytes());
        if auth_data[..32] != expected_rp_hash[..] {
            return Err(AppError::Unauthorized(
                "authenticatorData rpIdHash mismatch".to_string(),
            ));
        }
        let flags = auth_data[32];
        if (flags & FLAG_USER_PRESENT) == 0 || (flags & FLAG_USER_VERIFIED) == 0 {
            return Err(AppError::Unauthorized(
                "passkey requires both UP and UV (biometric/PIN verification)".to_string(),
            ));
        }
        let sign_count =
            u32::from_be_bytes([auth_data[33], auth_data[34], auth_data[35], auth_data[36]]);
        Ok(sign_count)
    }
}

enum ParsedCoseKey {
    Es256(P256VerifyingKey),
    EdDsa(ed25519_dalek::VerifyingKey),
}

/// WebAuthn authenticatorData flag: Attested Credential Data included (`AT`, bit 6).
pub const FLAG_ATTESTED_CRED_DATA: u8 = 0x40;

/// Decode a standard WebAuthn CBOR `attestationObject` into `(auth_data, credential_id, cose_public_key_bytes)`.
pub fn parse_attestation_object(att_bytes: &[u8]) -> AppResult<(Vec<u8>, Vec<u8>, Vec<u8>)> {
    use ciborium::Value;
    let val: Value = ciborium::from_reader(att_bytes)
        .map_err(|_| AppError::Validation("invalid CBOR attestationObject".to_string()))?;
    let Value::Map(entries) = val else {
        return Err(AppError::Validation(
            "attestationObject must be a CBOR map".to_string(),
        ));
    };
    let auth_data = entries
        .iter()
        .find_map(|(k, v)| match (k, v) {
            (Value::Text(key), Value::Bytes(bytes)) if key == "authData" => Some(bytes.clone()),
            _ => None,
        })
        .ok_or_else(|| AppError::Validation("attestationObject missing authData".to_string()))?;
    if auth_data.len() < 55 {
        return Err(AppError::Validation(
            "attestationObject authData shorter than 55 bytes".to_string(),
        ));
    }
    if (auth_data[32] & FLAG_ATTESTED_CRED_DATA) == 0 {
        return Err(AppError::Validation(
            "attestationObject authData missing AT (attested credential data) flag".to_string(),
        ));
    }
    let cred_id_len = u16::from_be_bytes([auth_data[53], auth_data[54]]) as usize;
    let cred_end = 55_usize
        .checked_add(cred_id_len)
        .ok_or_else(|| AppError::Validation("credential ID length overflow".to_string()))?;
    if cred_id_len == 0 || auth_data.len() <= cred_end {
        return Err(AppError::Validation(
            "attestationObject authData truncated inside credential data".to_string(),
        ));
    }
    let cred_id = auth_data[55..cred_end].to_vec();
    let cose_slice = &auth_data[cred_end..];
    let cose_val: Value = ciborium::from_reader(cose_slice).map_err(|_| {
        AppError::Validation("invalid COSE key inside attestationObject".to_string())
    })?;
    let mut cose_public_key = Vec::new();
    ciborium::into_writer(&cose_val, &mut cose_public_key)
        .map_err(|e| AppError::Internal(format!("re-encode COSE key failed: {e}")))?;
    Ok((auth_data, cred_id, cose_public_key))
}

/// Encode an uncompressed P-256 public key `(x, y)` into canonical CBOR COSE_Key bytes (`alg = -7`).
pub fn encode_es256_cose_key(x: &[u8; 32], y: &[u8; 32]) -> AppResult<Vec<u8>> {
    use ciborium::Value;
    let map = Value::Map(vec![
        (Value::Integer(1.into()), Value::Integer(2.into())), // kty: EC2
        (Value::Integer(3.into()), Value::Integer((-7).into())), // alg: ES256
        (Value::Integer((-1).into()), Value::Integer(1.into())), // crv: P-256
        (Value::Integer((-2).into()), Value::Bytes(x.to_vec())),
        (Value::Integer((-3).into()), Value::Bytes(y.to_vec())),
    ]);
    let mut buf = Vec::new();
    ciborium::into_writer(&map, &mut buf)
        .map_err(|e| AppError::Internal(format!("cbor encode failed: {e}")))?;
    Ok(buf)
}

fn parse_cose_public_key(cose_bytes: &[u8]) -> AppResult<ParsedCoseKey> {
    use ciborium::Value;
    let val: Value = ciborium::from_reader(cose_bytes)
        .map_err(|_| AppError::Validation("invalid CBOR COSE public key".to_string()))?;
    let Value::Map(entries) = val else {
        return Err(AppError::Validation(
            "COSE key must be CBOR map".to_string(),
        ));
    };
    let find_int = |k: i128| -> Option<i128> {
        entries.iter().find_map(|(ek, ev)| {
            if let (Value::Integer(ki), Value::Integer(vi)) = (ek, ev)
                && i128::from(*ki) == k
            {
                return Some(i128::from(*vi));
            }
            None
        })
    };
    let find_bytes = |k: i128| -> Option<&[u8]> {
        entries.iter().find_map(|(ek, ev)| {
            if let (Value::Integer(ki), Value::Bytes(vb)) = (ek, ev)
                && i128::from(*ki) == k
            {
                return Some(vb.as_slice());
            }
            None
        })
    };
    match find_int(3) {
        Some(-7) => {
            let x = find_bytes(-2)
                .ok_or_else(|| AppError::Validation("missing COSE ES256 x".to_string()))?;
            let y = find_bytes(-3)
                .ok_or_else(|| AppError::Validation("missing COSE ES256 y".to_string()))?;
            if x.len() != 32 || y.len() != 32 {
                return Err(AppError::Validation(
                    "invalid P-256 coordinate length".to_string(),
                ));
            }
            let mut sec1 = [0_u8; 65];
            sec1[0] = 0x04;
            sec1[1..33].copy_from_slice(x);
            sec1[33..65].copy_from_slice(y);
            let vk = P256VerifyingKey::from_sec1_bytes(&sec1)
                .map_err(|_| AppError::Validation("invalid P-256 public point".to_string()))?;
            Ok(ParsedCoseKey::Es256(vk))
        }
        Some(-8) => {
            let x = find_bytes(-2)
                .ok_or_else(|| AppError::Validation("missing COSE Ed25519 x".to_string()))?;
            let arr: [u8; 32] = x
                .try_into()
                .map_err(|_| AppError::Validation("invalid Ed25519 key length".to_string()))?;
            let vk = ed25519_dalek::VerifyingKey::from_bytes(&arr)
                .map_err(|_| AppError::Validation("invalid Ed25519 public key".to_string()))?;
            Ok(ParsedCoseKey::EdDsa(vk))
        }
        _ => Err(AppError::Validation(
            "unsupported COSE algorithm (expected ES256 -7 or EdDSA -8)".to_string(),
        )),
    }
}

fn verify_cose_signature(key: &ParsedCoseKey, msg: &[u8], sig: &[u8]) -> AppResult<()> {
    match key {
        ParsedCoseKey::Es256(vk) => {
            let parsed = P256Signature::from_der(sig)
                .or_else(|_| P256Signature::from_slice(sig))
                .map_err(|_| AppError::Unauthorized("malformed ES256 signature".to_string()))?;
            vk.verify(msg, &parsed).map_err(|_| {
                AppError::Unauthorized("ES256 signature verification failed".to_string())
            })
        }
        ParsedCoseKey::EdDsa(vk) => {
            let arr: [u8; 64] = sig
                .try_into()
                .map_err(|_| AppError::Unauthorized("malformed Ed25519 signature".to_string()))?;
            let parsed = ed25519_dalek::Signature::from_bytes(&arr);
            vk.verify_strict(msg, &parsed).map_err(|_| {
                AppError::Unauthorized("Ed25519 signature verification failed".to_string())
            })
        }
    }
}

fn b64_decode(val: &str, field: &str) -> AppResult<Vec<u8>> {
    URL_SAFE_NO_PAD
        .decode(val)
        .map_err(|_| AppError::Validation(format!("invalid base64url in {field}")))
}

/// Unit tests.
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
pub mod tests {
    use super::*;
    use app_cache::InMemoryCache;
    use p256::ecdsa::{SigningKey as P256SigningKey, signature::Signer as _};

    fn make_auth_data(rp_id: &str, flags: u8, sign_count: u32) -> Vec<u8> {
        let mut out = Vec::with_capacity(37);
        out.extend_from_slice(&Sha256::digest(rp_id.as_bytes()));
        out.push(flags);
        out.extend_from_slice(&sign_count.to_be_bytes());
        out
    }

    #[tokio::test]
    async fn es256_registration_login_origin_replay_and_sign_count_clone_guard() {
        let cache = Arc::new(InMemoryCache::default());
        let rp = WebAuthnCeremony::new(
            "app.truefill.local".to_string(),
            vec!["https://app.truefill.local".to_string()],
            cache,
        );
        let now = Utc::now();
        let op_id = Uuid::now_v7();

        // Deterministic ES256 keypair derived cleanly for test vector
        let sk_bytes = blake3::derive_key("test-webauthn-es256-vector-v1", b"truefill");
        let signing = P256SigningKey::from_bytes((&sk_bytes).into()).unwrap();
        let verifying = signing.verifying_key();
        let encoded_pt = verifying.to_sec1_point(false);
        let mut x = [0_u8; 32];
        let mut y = [0_u8; 32];
        x.copy_from_slice(&encoded_pt.as_bytes()[1..33]);
        y.copy_from_slice(&encoded_pt.as_bytes()[33..65]);
        let cose_key = encode_es256_cose_key(&x, &y).unwrap();
        let cred_id = b"touchid-cred-001".to_vec();

        // 1. Register passkey cleanly
        let reg_chal = rp.start_registration(now).await.unwrap();
        let reg_client = format!(
            r#"{{"type":"webauthn.create","challenge":"{}","origin":"https://app.truefill.local"}}"#,
            reg_chal.challenge_b64
        );
        let reg_auth = make_auth_data(
            "app.truefill.local",
            FLAG_USER_PRESENT | FLAG_USER_VERIFIED,
            1,
        );
        rp.finish_registration(
            op_id,
            &FinishRegistrationRequest {
                challenge_id: reg_chal.challenge_id,
                label: "Mac Touch ID".to_string(),
                credential_id_b64: URL_SAFE_NO_PAD.encode(&cred_id),
                client_data_json_b64: URL_SAFE_NO_PAD.encode(reg_client.as_bytes()),
                attestation_object_b64: None,
                authenticator_data_b64: Some(URL_SAFE_NO_PAD.encode(&reg_auth)),
                cose_public_key_b64: Some(URL_SAFE_NO_PAD.encode(&cose_key)),
                transports: vec!["internal".to_string()],
            },
            now,
        )
        .await
        .unwrap();

        // 2. Valid login with advancing sign_count = 2
        let auth_chal = rp.start_authentication(now).await.unwrap();
        let auth_client = format!(
            r#"{{"type":"webauthn.get","challenge":"{}","origin":"https://app.truefill.local"}}"#,
            auth_chal.challenge_b64
        );
        let auth_data = make_auth_data(
            "app.truefill.local",
            FLAG_USER_PRESENT | FLAG_USER_VERIFIED,
            2,
        );
        let mut msg = auth_data.clone();
        msg.extend_from_slice(&Sha256::digest(auth_client.as_bytes()));
        let sig: P256Signature = signing.sign(&msg);
        let login_req = FinishAuthenticationRequest {
            challenge_id: auth_chal.challenge_id,
            credential_id_b64: URL_SAFE_NO_PAD.encode(&cred_id),
            client_data_json_b64: URL_SAFE_NO_PAD.encode(auth_client.as_bytes()),
            authenticator_data_b64: URL_SAFE_NO_PAD.encode(&auth_data),
            signature_b64: URL_SAFE_NO_PAD.encode(sig.to_der().as_bytes()),
        };
        let verified_op = rp.finish_authentication(&login_req, now).await.unwrap();
        assert_eq!(verified_op, op_id);

        // 3. Replaying the consumed challenge fails
        assert!(rp.finish_authentication(&login_req, now).await.is_err());

        // 4. Origin mismatch fails
        let bad_origin_chal = rp.start_authentication(now).await.unwrap();
        let bad_client = format!(
            r#"{{"type":"webauthn.get","challenge":"{}","origin":"https://evil.example"}}"#,
            bad_origin_chal.challenge_b64
        );
        let bad_auth = make_auth_data(
            "app.truefill.local",
            FLAG_USER_PRESENT | FLAG_USER_VERIFIED,
            3,
        );
        let mut bad_msg = bad_auth.clone();
        bad_msg.extend_from_slice(&Sha256::digest(bad_client.as_bytes()));
        let bad_sig: P256Signature = signing.sign(&bad_msg);
        assert!(
            rp.finish_authentication(
                &FinishAuthenticationRequest {
                    challenge_id: bad_origin_chal.challenge_id,
                    credential_id_b64: URL_SAFE_NO_PAD.encode(&cred_id),
                    client_data_json_b64: URL_SAFE_NO_PAD.encode(bad_client.as_bytes()),
                    authenticator_data_b64: URL_SAFE_NO_PAD.encode(&bad_auth),
                    signature_b64: URL_SAFE_NO_PAD.encode(bad_sig.to_der().as_bytes()),
                },
                now,
            )
            .await
            .is_err()
        );

        // 5. sign_count regression (2 -> 2) triggers clone-detection rejection!
        let clone_chal = rp.start_authentication(now).await.unwrap();
        let clone_client = format!(
            r#"{{"type":"webauthn.get","challenge":"{}","origin":"https://app.truefill.local"}}"#,
            clone_chal.challenge_b64
        );
        let clone_auth = make_auth_data(
            "app.truefill.local",
            FLAG_USER_PRESENT | FLAG_USER_VERIFIED,
            2,
        );
        let mut clone_msg = clone_auth.clone();
        clone_msg.extend_from_slice(&Sha256::digest(clone_client.as_bytes()));
        let clone_sig: P256Signature = signing.sign(&clone_msg);
        let err = rp
            .finish_authentication(
                &FinishAuthenticationRequest {
                    challenge_id: clone_chal.challenge_id,
                    credential_id_b64: URL_SAFE_NO_PAD.encode(&cred_id),
                    client_data_json_b64: URL_SAFE_NO_PAD.encode(clone_client.as_bytes()),
                    authenticator_data_b64: URL_SAFE_NO_PAD.encode(&clone_auth),
                    signature_b64: URL_SAFE_NO_PAD.encode(clone_sig.to_der().as_bytes()),
                },
                now,
            )
            .await
            .unwrap_err();
        assert!(err.to_string().contains("sign_count regression"));
    }

    #[tokio::test]
    async fn cbor_attestation_object_registration_and_delete_passkey() {
        use ciborium::Value;
        let cache = Arc::new(InMemoryCache::default());
        let rp = WebAuthnCeremony::new(
            "app.truefill.local".to_string(),
            vec!["https://app.truefill.local".to_string()],
            cache,
        );
        let now = Utc::now();
        let sk_bytes = blake3::derive_key("test-webauthn-cbor-vector-v1", b"truefill");
        let signing = P256SigningKey::from_bytes((&sk_bytes).into()).unwrap();
        let verifying = signing.verifying_key();
        let encoded_pt = verifying.to_sec1_point(false);
        let mut x = [0_u8; 32];
        let mut y = [0_u8; 32];
        x.copy_from_slice(&encoded_pt.as_bytes()[1..33]);
        y.copy_from_slice(&encoded_pt.as_bytes()[33..65]);
        let cose_key = encode_es256_cose_key(&x, &y).unwrap();
        let cred_id = b"cbor-cred-id-987654".to_vec();

        // Build WebAuthn authenticatorData with AT flag (0x40), AAGUID (16B), credIdLen (2B), credId, COSE key
        let mut auth_data = Vec::new();
        auth_data.extend_from_slice(&Sha256::digest(b"app.truefill.local"));
        auth_data.push(FLAG_USER_PRESENT | FLAG_USER_VERIFIED | FLAG_ATTESTED_CRED_DATA);
        auth_data.extend_from_slice(&0_u32.to_be_bytes());
        auth_data.extend_from_slice(&[0_u8; 16]); // AAGUID
        auth_data.extend_from_slice(&(cred_id.len() as u16).to_be_bytes());
        auth_data.extend_from_slice(&cred_id);
        auth_data.extend_from_slice(&cose_key);

        let att_map = Value::Map(vec![
            (
                Value::Text("fmt".to_string()),
                Value::Text("none".to_string()),
            ),
            (Value::Text("authData".to_string()), Value::Bytes(auth_data)),
        ]);
        let mut att_bytes = Vec::new();
        ciborium::into_writer(&att_map, &mut att_bytes).unwrap();

        let reg_chal = rp.start_registration(now).await.unwrap();
        let client_json = format!(
            r#"{{"type":"webauthn.create","challenge":"{}","origin":"https://app.truefill.local"}}"#,
            reg_chal.challenge_b64
        );
        let cred_id_b64 = URL_SAFE_NO_PAD.encode(&cred_id);
        let saved = rp
            .finish_registration(
                Uuid::now_v7(),
                &FinishRegistrationRequest {
                    challenge_id: reg_chal.challenge_id,
                    label: "CBOR Touch ID".to_string(),
                    credential_id_b64: cred_id_b64.clone(),
                    client_data_json_b64: URL_SAFE_NO_PAD.encode(client_json.as_bytes()),
                    authenticator_data_b64: None,
                    cose_public_key_b64: None,
                    attestation_object_b64: Some(URL_SAFE_NO_PAD.encode(&att_bytes)),
                    transports: vec!["internal".to_string()],
                },
                now,
            )
            .await
            .unwrap();
        assert_eq!(saved.label, "CBOR Touch ID");
        assert_eq!(rp.list_passkeys().unwrap().len(), 1);

        // Delete removes passkey cleanly and second delete returns NotFound
        rp.delete_passkey(&cred_id_b64).await.unwrap();
        assert!(rp.delete_passkey(&cred_id_b64).await.is_err());
        assert!(rp.list_passkeys().unwrap().is_empty());
    }
}
