//! OpenBao Transit Ed25519 non-exportable signing client (`POST /v1/transit/sign/truefill-cert-signer`)
//! and key-rotation public-key loader (`GET /v1/transit/keys/truefill-cert-signer`)
//! for approval gates `283 B` `PromotionCert` payloads (`tf-p2-f6-t2`).

use std::collections::BTreeMap;
use std::sync::RwLock;
use std::sync::atomic::{AtomicBool, Ordering};

use app_core::SecretString;
use app_pools::HttpClientPool;
use async_trait::async_trait;
use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use ed25519_dalek::{Signer, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use tf_governance::cert::{CERT_CANONICAL_LEN, CERT_SIGNATURE_LEN};
use thiserror::Error;

/// Canonical OpenBao Transit key name for promotion certificate signing.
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
    /// OpenBao returned a malformed signature or public key format.
    #[error("OpenBao Transit returned invalid Ed25519 material: {0}")]
    MalformedSignature(String),
}

/// Port abstracting OpenBao Transit `POST /v1/transit/sign/{key}` and key rotation lookup.
#[async_trait]
pub trait OpenBaoCertSigner: Send + Sync {
    /// Sign the exact `283 B` `TRUEFILL-CERT-V1` canonical payload.
    async fn sign_canonical_283(
        &self,
        canonical_payload: &[u8; CERT_CANONICAL_LEN],
    ) -> Result<TransitSignResult, OpenBaoSignError>;

    /// Return the active pinned Ed25519 verifying key + version for local `CertCache` validation.
    fn verifying_key(&self) -> (u32, VerifyingKey);

    /// Return all known rotated Ed25519 verifying keys keyed by version.
    fn verifying_keys(&self) -> BTreeMap<u32, VerifyingKey> {
        let mut map = BTreeMap::new();
        let (ver, vk) = self.verifying_key();
        map.insert(ver, vk);
        map
    }

    /// True if signer currently has pinned verifying keys loaded and is ready to sign.
    fn is_ready(&self) -> bool {
        true
    }
}

/// Production HTTP client signing via OpenBao Transit through [`HttpClientPool`] (`ARCH-05`).
#[derive(Clone)]
pub struct HttpOpenBaoCertSigner {
    http: HttpClientPool,
    openbao_addr: String,
    vault_token: SecretString,
    key_name: String,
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

#[derive(Deserialize)]
struct TransitKeysResp {
    data: TransitKeysData,
}

#[derive(Deserialize)]
struct TransitKeysData {
    keys: BTreeMap<String, TransitKeyEntry>,
    #[serde(default = "default_key_ver")]
    latest_version: u32,
}

#[derive(Deserialize)]
struct TransitKeyEntry {
    public_key: String,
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
        Self::with_key_name(
            http,
            openbao_addr,
            vault_token,
            OPENBAO_CERT_SIGNER_KEY,
            key_version,
            verifying_key,
        )
    }

    /// Construct a new OpenBao Transit HTTP signer with explicit Transit key name.
    #[must_use]
    pub fn with_key_name(
        http: HttpClientPool,
        openbao_addr: impl Into<String>,
        vault_token: SecretString,
        key_name: impl Into<String>,
        key_version: u32,
        verifying_key: VerifyingKey,
    ) -> Self {
        Self {
            http,
            openbao_addr: openbao_addr.into().trim_end_matches('/').to_string(),
            vault_token,
            key_name: key_name.into().trim().to_string(),
            verifying_key,
            key_version: key_version.max(1),
        }
    }

    /// Fetch all rotated Ed25519 verifying keys from `GET /v1/transit/keys/{key_name}`.
    pub async fn fetch_verifying_keys(
        &self,
    ) -> Result<(u32, BTreeMap<u32, VerifyingKey>), OpenBaoSignError> {
        let url = format!("{}/v1/transit/keys/{}", self.openbao_addr, self.key_name);
        let resp = self
            .http
            .client()
            .get(&url)
            .header("X-Vault-Token", self.vault_token.expose())
            .send()
            .await
            .map_err(|e| OpenBaoSignError::Unavailable(e.to_string()))?;

        if !resp.status().is_success() {
            return Err(OpenBaoSignError::Unavailable(format!(
                "OpenBao Transit key fetch HTTP {}",
                resp.status()
            )));
        }

        let parsed: TransitKeysResp = resp
            .json()
            .await
            .map_err(|e| OpenBaoSignError::MalformedSignature(e.to_string()))?;
        let mut keys = BTreeMap::new();
        for (ver_str, entry) in parsed.data.keys {
            let ver = ver_str.parse::<u32>().map_err(|_| {
                OpenBaoSignError::MalformedSignature(format!("invalid key version '{ver_str}'"))
            })?;
            let raw = BASE64
                .decode(entry.public_key.trim())
                .map_err(|e| OpenBaoSignError::MalformedSignature(e.to_string()))?;
            let key_bytes: [u8; 32] = raw.try_into().map_err(|_| {
                OpenBaoSignError::MalformedSignature(
                    "decoded Ed25519 public key length != 32".into(),
                )
            })?;
            let vk = VerifyingKey::from_bytes(&key_bytes).map_err(|e| {
                OpenBaoSignError::MalformedSignature(format!("invalid Ed25519 public key: {e}"))
            })?;
            keys.insert(ver, vk);
        }
        if keys.is_empty() {
            return Err(OpenBaoSignError::MalformedSignature(
                "OpenBao Transit returned zero key versions".into(),
            ));
        }
        let latest = parsed
            .data
            .latest_version
            .max(*keys.keys().next_back().unwrap_or(&1));
        Ok((latest, keys))
    }
}

#[async_trait]
impl OpenBaoCertSigner for HttpOpenBaoCertSigner {
    async fn sign_canonical_283(
        &self,
        canonical_payload: &[u8; CERT_CANONICAL_LEN],
    ) -> Result<TransitSignResult, OpenBaoSignError> {
        let url = format!("{}/v1/transit/sign/{}", self.openbao_addr, self.key_name);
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

/// Fail-closed production OpenBao Transit signer that supports sealed startup:
/// fetches rotated public keys lazily once OpenBao is unsealed and NEVER falls back to local signing.
pub struct LazyOpenBaoCertSigner {
    inner: HttpOpenBaoCertSigner,
    state: RwLock<(u32, BTreeMap<u32, VerifyingKey>)>,
}

impl LazyOpenBaoCertSigner {
    /// Construct a new lazy OpenBao Transit signer with zero local private key material.
    #[must_use]
    pub fn new(
        http: HttpClientPool,
        openbao_addr: impl Into<String>,
        vault_token: SecretString,
        key_name: impl Into<String>,
    ) -> Self {
        let placeholder_vk = SigningKey::from_bytes(&[1_u8; 32]).verifying_key();
        Self {
            inner: HttpOpenBaoCertSigner::with_key_name(
                http,
                openbao_addr,
                vault_token,
                key_name,
                1,
                placeholder_vk,
            ),
            state: RwLock::new((0, BTreeMap::new())),
        }
    }

    /// Refresh rotated public keys from OpenBao Transit (`GET /v1/transit/keys/{key}`).
    pub async fn refresh_verifying_keys(
        &self,
    ) -> Result<(u32, BTreeMap<u32, VerifyingKey>), OpenBaoSignError> {
        let (latest, keys) = self.inner.fetch_verifying_keys().await?;
        if let Ok(mut guard) = self.state.write() {
            *guard = (latest, keys.clone());
        }
        Ok((latest, keys))
    }
}

#[async_trait]
impl OpenBaoCertSigner for LazyOpenBaoCertSigner {
    async fn sign_canonical_283(
        &self,
        canonical_payload: &[u8; CERT_CANONICAL_LEN],
    ) -> Result<TransitSignResult, OpenBaoSignError> {
        let needs_fetch = self.state.read().map(|g| g.1.is_empty()).unwrap_or(true);
        if needs_fetch {
            self.refresh_verifying_keys().await?;
        }
        let signed = self.inner.sign_canonical_283(canonical_payload).await?;
        // If OpenBao rotated to a newer key_version mid-session, refresh public keys immediately.
        let missing_ver = self
            .state
            .read()
            .map(|g| !g.1.contains_key(&signed.key_version))
            .unwrap_or(true);
        if missing_ver {
            let _ = self.refresh_verifying_keys().await;
        }
        Ok(signed)
    }

    fn verifying_key(&self) -> (u32, VerifyingKey) {
        if let Ok(guard) = self.state.read()
            && let Some(vk) = guard
                .1
                .get(&guard.0)
                .or_else(|| guard.1.values().next_back())
        {
            return (guard.0.max(1), *vk);
        }
        (0, self.inner.verifying_key)
    }

    fn verifying_keys(&self) -> BTreeMap<u32, VerifyingKey> {
        self.state.read().map(|g| g.1.clone()).unwrap_or_default()
    }

    fn is_ready(&self) -> bool {
        self.state.read().map(|g| !g.1.is_empty()).unwrap_or(false)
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
        let derived = blake3::derive_key("truefill governance ed25519 signer v1", seed_material);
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

    fn is_ready(&self) -> bool {
        self.available.load(Ordering::SeqCst)
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::unwrap_used)]
mod tests {
    use super::*;
    use app_config::AppConfig;
    use axum::{
        Json, Router,
        extract::State,
        http::StatusCode,
        routing::{get, post},
    };
    use std::sync::Arc;
    use tokio::net::TcpListener;

    #[derive(Clone)]
    struct MockTransitState {
        k1: SigningKey,
        k2: SigningKey,
        sealed: Arc<AtomicBool>,
    }

    #[tokio::test]
    async fn lazy_openbao_signer_handles_rotation_verify_strict_and_sealed_503() {
        let state = MockTransitState {
            k1: SigningKey::from_bytes(&[0x11; 32]),
            k2: SigningKey::from_bytes(&[0x22; 32]),
            sealed: Arc::new(AtomicBool::new(true)),
        };

        let mock_app =
            Router::new()
                .route(
                    "/v1/transit/keys/truefill-cert-signer",
                    get(|State(st): State<MockTransitState>| async move {
                        if st.sealed.load(Ordering::SeqCst) {
                            return (
                                StatusCode::SERVICE_UNAVAILABLE,
                                Json(serde_json::json!({"errors":["Vault is sealed"]})),
                            );
                        }
                        let pk1 = BASE64.encode(st.k1.verifying_key().to_bytes());
                        let pk2 = BASE64.encode(st.k2.verifying_key().to_bytes());
                        (
                            StatusCode::OK,
                            Json(serde_json::json!({
                                "data": {
                                    "latest_version": 2,
                                    "keys": {
                                        "1": { "public_key": pk1 },
                                        "2": { "public_key": pk2 }
                                    }
                                }
                            })),
                        )
                    }),
                )
                .route(
                    "/v1/transit/sign/truefill-cert-signer",
                    post(
                        |State(st): State<MockTransitState>,
                         Json(body): Json<serde_json::Value>| async move {
                            if st.sealed.load(Ordering::SeqCst) {
                                return (
                                    StatusCode::SERVICE_UNAVAILABLE,
                                    Json(serde_json::json!({"errors":["Vault is sealed"]})),
                                );
                            }
                            let raw = BASE64.decode(body["input"].as_str().unwrap()).unwrap();
                            let sig = st.k2.sign(&raw).to_bytes();
                            let sig_b64 = BASE64.encode(sig);
                            (
                                StatusCode::OK,
                                Json(serde_json::json!({
                                    "data": {
                                        "signature": format!("vault:v2:{sig_b64}"),
                                        "key_version": 2
                                    }
                                })),
                            )
                        },
                    ),
                )
                .with_state(state.clone());

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            axum::serve(listener, mock_app).await.unwrap();
        });

        let cfg = AppConfig::for_tests();
        let http = HttpClientPool::build(&cfg).unwrap();
        let signer = LazyOpenBaoCertSigner::new(
            http,
            format!("http://{addr}"),
            SecretString::new("test-token"),
            OPENBAO_CERT_SIGNER_KEY,
        );
        let payload = [0xAB_u8; CERT_CANONICAL_LEN];

        // While sealed -> fail closed Unavailable (503) & is_ready() == false.
        assert!(!signer.is_ready());
        assert!(matches!(
            signer.sign_canonical_283(&payload).await,
            Err(OpenBaoSignError::Unavailable(_))
        ));

        // After unseal -> fetches v1+v2 rotated keys and signs strictly with v2.
        state.sealed.store(false, Ordering::SeqCst);
        let res = signer.sign_canonical_283(&payload).await.unwrap();
        assert!(signer.is_ready());
        assert_eq!(res.key_version, 2);
        let keys = signer.verifying_keys();
        assert_eq!(keys.len(), 2);
        keys.get(&2)
            .unwrap()
            .verify_strict(
                &payload,
                &ed25519_dalek::Signature::from_bytes(&res.signature),
            )
            .unwrap();

        server.abort();
    }
}
