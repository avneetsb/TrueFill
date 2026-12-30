//! OpenBao Transit Ed25519 non-exportable signing client (`POST /v1/transit/sign/truefill-cert-signer`)
//! for C18 `283 B` `PromotionCert` payloads (`tf-p2-f6-t2`, `FR-C18-04`, `PRE-C18-04`).

use std::sync::atomic::{AtomicBool, Ordering};

use app_core::SecretString;
use app_pools::HttpClientPool;
use async_trait::async_trait;
use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use ed25519_dalek::{Signer, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use tf_governance::cert::{CERT_CANONICAL_LEN, CERT_SIGNATURE_LEN};
use thiserror::Error;

/// Canonical OpenBao Transit key name for C18 promotion certificate signing.
pub const OPENBAO_CERT_SIGNER_KEY: &str = "truefill-cert-signer";

/// Signed Ed25519 digest returned by an [`OpenBaoCertSigner`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransitSignResult {
    /// Non-malleable 64-byte Ed25519 signature over the exact 283-byte canonical payload.
    pub signature: [u8; CERT_SIGNATURE_LEN],
    /// OpenBao Transit key version (`>= 1`).
    pub key_version: u32,
}

/// Errors returned when calling OpenBao Transit signing (`HTTP 503` fail-closed on outage).
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum OpenBaoSignError {
    /// OpenBao Transit endpoint is unreachable or returned non-2xx -> fail closed `503`.
    #[error("OpenBao Transit signer unavailable: {0}")]
    Unavailable(String),
    /// OpenBao returned a malformed signature format.
    #[error("OpenBao Transit returned invalid Ed25519 signature: {0}")]
    MalformedSignature(String),
}

/// Port abstracting OpenBao Transit `POST /v1/transit/sign/truefill-cert-signer`.
#[async_trait]
pub trait OpenBaoCertSigner: Send + Sync {
    /// Sign the exact `283 B` `TRUEFILL-CERT-V1` canonical payload.
    async fn sign_canonical_283(
        &self,
        canonical_payload: &[u8; CERT_CANONICAL_LEN],
    ) -> Result<TransitSignResult, OpenBaoSignError>;

    /// Return the pinned Ed25519 verifying key + version for local `CertCache` validation.
    fn verifying_key(&self) -> (u32, VerifyingKey);
}

/// Production HTTP client signing via OpenBao Transit through [`HttpClientPool`] (`ARCH-05`).
#[derive(Clone)]
pub struct HttpOpenBaoCertSigner {
    http: HttpClientPool,
    openbao_addr: String,
    vault_token: SecretString,
    verifying_key: VerifyingKey,
    key_version: u32,
}

#[derive(Serialize)]
struct TransitSignReq<'a> {
    input: &'a str,
}

#[derive(Deserialize)]
struct TransitSignResp {
    data: TransitSignData,
}

#[derive(Deserialize)]
struct TransitSignData {
    signature: String,
    #[serde(default = "default_key_ver")]
    key_version: u32,
}

const fn default_key_ver() -> u32 {
    1
}

impl HttpOpenBaoCertSigner {
    /// Construct a new OpenBao Transit HTTP signer backed by [`HttpClientPool`].
    #[must_use]
    pub fn new(
        http: HttpClientPool,
        openbao_addr: impl Into<String>,
        vault_token: SecretString,
        key_version: u32,
        verifying_key: VerifyingKey,
    ) -> Self {
        Self {
            http,
            openbao_addr: openbao_addr.into().trim_end_matches('/').to_string(),
            vault_token,
            verifying_key,
            key_version: key_version.max(1),
        }
    }
}

#[async_trait]
impl OpenBaoCertSigner for HttpOpenBaoCertSigner {
    async fn sign_canonical_283(
        &self,
        canonical_payload: &[u8; CERT_CANONICAL_LEN],
    ) -> Result<TransitSignResult, OpenBaoSignError> {
        let url = format!(
            "{}/v1/transit/sign/{OPENBAO_CERT_SIGNER_KEY}",
            self.openbao_addr
        );
        let input_b64 = BASE64.encode(canonical_payload);
        let resp = self
            .http
            .client()
            .post(&url)
            .header("X-Vault-Token", self.vault_token.expose())
            .json(&TransitSignReq { input: &input_b64 })
            .send()
            .await
            .map_err(|e| OpenBaoSignError::Unavailable(e.to_string()))?;

        if !resp.status().is_success() {
            return Err(OpenBaoSignError::Unavailable(format!(
                "OpenBao Transit HTTP {}",
                resp.status()
            )));
        }

        let parsed: TransitSignResp = resp
            .json()
            .await
            .map_err(|e| OpenBaoSignError::MalformedSignature(e.to_string()))?;
        // OpenBao format: `vault:v<N>:<base64_sig>`
        let b64_part = parsed.data.signature.rsplit(':').next().ok_or_else(|| {
            OpenBaoSignError::MalformedSignature("missing signature segment".into())
        })?;
        let raw_sig = BASE64
            .decode(b64_part)
            .map_err(|e| OpenBaoSignError::MalformedSignature(e.to_string()))?;
        let sig: [u8; CERT_SIGNATURE_LEN] = raw_sig.try_into().map_err(|_| {
            OpenBaoSignError::MalformedSignature("decoded signature length != 64".into())
        })?;

        Ok(TransitSignResult {
            signature: sig,
            key_version: parsed.data.key_version.max(self.key_version),
        })
    }

    fn verifying_key(&self) -> (u32, VerifyingKey) {
        (self.key_version, self.verifying_key)
    }
}

/// Deterministic local Ed25519 signer used in dev/paper/tests with outage toggle (`503` drill).
pub struct LocalEd25519CertSigner {
    signing_key: SigningKey,
    key_version: u32,
    available: AtomicBool,
}

impl LocalEd25519CertSigner {
    /// Derive a deterministic Ed25519 keypair from gateway secret material (zero hardcoded keys).
    #[must_use]
    pub fn from_seed_material(seed_material: &[u8], key_version: u32) -> Self {
        let derived = blake3::derive_key("truefill c18 ed25519 signer v1", seed_material);
        let signing_key = SigningKey::from_bytes(&derived);
        Self {
            signing_key,
            key_version: key_version.max(1),
            available: AtomicBool::new(true),
        }
    }

    /// Toggle simulated OpenBao Transit reachability (`false` forces fail-closed `503`).
    pub fn set_available(&self, available: bool) {
        self.available.store(available, Ordering::SeqCst);
    }
}

#[async_trait]
impl OpenBaoCertSigner for LocalEd25519CertSigner {
    async fn sign_canonical_283(
        &self,
        canonical_payload: &[u8; CERT_CANONICAL_LEN],
    ) -> Result<TransitSignResult, OpenBaoSignError> {
        if !self.available.load(Ordering::SeqCst) {
            return Err(OpenBaoSignError::Unavailable(
                "simulated OpenBao Transit outage".to_string(),
            ));
        }
        let sig = self.signing_key.sign(canonical_payload).to_bytes();
        Ok(TransitSignResult {
            signature: sig,
            key_version: self.key_version,
        })
    }

    fn verifying_key(&self) -> (u32, VerifyingKey) {
        (self.key_version, self.signing_key.verifying_key())
    }
}
