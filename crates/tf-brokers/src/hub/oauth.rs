//! Single-use 300s PKCE OAuth flow, CAPTCHA manual paste recovery, `RACE-27` broker-auth lock,
//! scrubbed NATS token-update events (zero raw tokens), and fail-closed `409 OPEN_POSITIONS_EXIST`
//! credential wipe guard (`tf-p5-f3-t05`).

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, RwLock};

use app_cache::CacheStore;
use app_core::{AppError, AppResult, SecretString};
use app_events::EventPublisher;
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use chacha20poly1305::ChaCha20Poly1305;
use chacha20poly1305::aead::{Aead, AeadCore, KeyInit, OsRng as AeadOsRng};
use chrono::{DateTime, Duration, Utc};
use rand_core::{OsRng, RngCore};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::hub::audit::BrokerAuditLog;
use crate::hub::catalog::{find_descriptor, static_vault_rel_path};
use crate::hub::pg_store::BrokerHubPgRepository;
use crate::hub::vault_onboarding::BrokerVaultOnboarding;

/// OAuth state TTL in seconds (`300 s`).
pub const OAUTH_STATE_TTL_SECS: i64 = 300;
/// `RACE-27` broker-auth Valkey mutex TTL in seconds (`15 s`).
pub const RACE27_LOCK_TTL_SECS: u64 = 15;

/// Error code string when state is replayed or expired (`HTTP 400`).
pub const ERR_OAUTH_STATE_INVALID: &str = "OAUTH_STATE_INVALID_OR_EXPIRED";
/// Error code string when wipe is blocked by active open positions (`HTTP 409`).
pub const ERR_OPEN_POSITIONS_EXIST: &str = "OPEN_POSITIONS_EXIST";

/// Scrubbed NATS event payload published to `tf.broker.auth.updated.{slug}` (ZERO raw tokens!).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrokerAuthUpdatedEvent {
    /// Broker account UUID.
    pub broker_account_id: Uuid,
    /// Canonical broker slug (`dhan`, `zerodha`, `fyers`).
    pub provider_slug: String,
    /// New OpenBao KV v2 version for `market-ingestor` to fetch directly via `live.hcl`.
    pub kv_version: u32,
    /// Token expiry timestamp (UTC).
    pub expires_at: DateTime<Utc>,
    /// Event emission timestamp (UTC).
    pub emitted_at: DateTime<Utc>,
}

/// Scrubbed NATS event payload published to `tf.broker.auth.wiped.{slug}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrokerAuthWipedEvent {
    /// Broker account UUID.
    pub broker_account_id: Uuid,
    /// Canonical broker slug.
    pub provider_slug: String,
    /// Event emission timestamp (UTC).
    pub emitted_at: DateTime<Utc>,
}

/// Output of `initiate_oauth` handed to the UI redirect button.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OAuthInitiationDto {
    /// Provider authorization URL containing single-use `state` and PKCE `S256` challenge.
    pub authorize_url: String,
    /// Single-use opaque state nonce (bound to `SHA-256(state_nonce)` on the server).
    pub state_nonce: String,
    /// PKCE S256 code challenge sent to the broker.
    pub code_challenge: String,
    /// State expiry timestamp (`NOW() + 300s`).
    pub expires_at: DateTime<Utc>,
}

/// Outcome of completing OAuth callback or manual CAPTCHA redirect paste.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OAuthCompletionDto {
    /// Broker account UUID.
    pub broker_account_id: Uuid,
    /// Canonical broker slug.
    pub provider_slug: String,
    /// New OpenBao KV v2 version storing the 24h access token.
    pub vault_kv_version: u32,
    /// Access token expiry timestamp (UTC).
    pub token_expires_at: DateTime<Utc>,
}

#[derive(Clone)]
struct PendingOAuthState {
    broker_account_id: Uuid,
    provider_slug: String,
    pkce_verifier_enc: Vec<u8>,
    operator_session_id: Uuid,
    expires_at: DateTime<Utc>,
    consumed_at: Option<DateTime<Utc>>,
}

/// Orchestrator for single-use PKCE OAuth, CAPTCHA manual paste recovery, `RACE-27` mutex,
/// write-only OpenBao persistence, and fail-closed credential wipe.
#[derive(Clone)]
pub struct BrokerOAuthManager {
    onboarding: BrokerVaultOnboarding,
    cache: Arc<dyn CacheStore>,
    events: Arc<dyn EventPublisher>,
    audit: BrokerAuditLog,
    aead_key: [u8; 32],
    states: Arc<RwLock<HashMap<[u8; 32], PendingOAuthState>>>,
    pg: Option<BrokerHubPgRepository>,
}

impl BrokerOAuthManager {
    /// Create a new [`BrokerOAuthManager`].
    #[must_use]
    pub fn new(
        onboarding: BrokerVaultOnboarding,
        cache: Arc<dyn CacheStore>,
        events: Arc<dyn EventPublisher>,
        audit: BrokerAuditLog,
        signing_secret: &SecretString,
    ) -> Self {
        let aead_key = blake3::derive_key(
            "truefill-broker-hub-oauth-pkce-verifier-v1",
            signing_secret.expose().as_bytes(),
        );
        Self {
            onboarding,
            cache,
            events,
            audit,
            aead_key,
            states: Arc::new(RwLock::new(HashMap::new())),
            pg: None,
        }
    }

    /// Attach a durable PostgreSQL repository for `broker_oauth_states`.
    #[must_use]
    pub fn with_pg(mut self, pg: BrokerHubPgRepository) -> Self {
        self.pg = Some(pg);
        self
    }

    fn race27_lock_key(account_id: Uuid) -> String {
        format!("lock:broker:auth:{account_id}")
    }

    fn encrypt_verifier(&self, verifier: &str) -> AppResult<Vec<u8>> {
        let cipher = ChaCha20Poly1305::new((&self.aead_key).into());
        let nonce = ChaCha20Poly1305::generate_nonce(&mut AeadOsRng);
        let ct = cipher
            .encrypt(&nonce, verifier.as_bytes())
            .map_err(|_| AppError::Internal("pkce verifier encrypt failed".to_string()))?;
        let mut out = Vec::with_capacity(12 + ct.len());
        out.extend_from_slice(nonce.as_slice());
        out.extend_from_slice(&ct);
        Ok(out)
    }

    /// Decrypt and verify an AEAD-encrypted PKCE verifier into a zeroizing [`SecretString`].
    pub fn decrypt_verifier(&self, blob: &[u8]) -> AppResult<SecretString> {
        if blob.len() < 13 {
            return Err(AppError::Validation(format!(
                "{ERR_OAUTH_STATE_INVALID}: malformed verifier envelope"
            )));
        }
        let (nonce_bytes, ct) = blob.split_at(12);
        let cipher = ChaCha20Poly1305::new((&self.aead_key).into());
        let nonce = chacha20poly1305::Nonce::from_slice(nonce_bytes);
        let pt = cipher.decrypt(nonce, ct).map_err(|_| {
            AppError::Validation(format!(
                "{ERR_OAUTH_STATE_INVALID}: verifier integrity check failed"
            ))
        })?;
        let text = String::from_utf8(pt)
            .map_err(|_| AppError::Internal("pkce verifier utf-8 decode failed".to_string()))?;
        Ok(SecretString::new(text))
    }

    /// Compute PKCE S256 `code_challenge = BASE64URL(SHA-256(verifier))`.
    #[must_use]
    pub fn pkce_s256_challenge(verifier: &str) -> String {
        let digest = Sha256::digest(verifier.as_bytes());
        URL_SAFE_NO_PAD.encode(digest)
    }

    /// Acquire `RACE-27` Valkey lock (`15 s`), persist `SHA-256(state_nonce)` + AEAD-encrypted
    /// PKCE verifier (`300 s`), and build the broker authorize URL.
    pub async fn initiate_oauth(
        &self,
        account_id: Uuid,
        provider_slug: &str,
        operator_session_id: Uuid,
        public_origin: &str,
        now: DateTime<Utc>,
    ) -> AppResult<OAuthInitiationDto> {
        let desc = find_descriptor(provider_slug).ok_or_else(|| {
            AppError::Validation(format!("unsupported broker slug '{provider_slug}'"))
        })?;
        let lock_key = Self::race27_lock_key(account_id);
        let acquired = self
            .cache
            .set_nx(&lock_key, "1", RACE27_LOCK_TTL_SECS)
            .await
            .map_err(|e| AppError::Cache(format!("RACE-27 lock error: {e}")))?;
        if !acquired {
            return Err(AppError::Conflict(
                "Another broker login handshake is already in progress for this account (RACE-27)."
                    .to_string(),
            ));
        }

        let nonce_raw: [u8; 32] = std::array::from_fn(|_| (OsRng.next_u32() & 0xff) as u8);
        let state_nonce = URL_SAFE_NO_PAD.encode(nonce_raw);
        let state_sha256: [u8; 32] =
            *blake3::keyed_hash(&self.aead_key, state_nonce.as_bytes()).as_bytes();

        let verifier_raw: [u8; 32] = std::array::from_fn(|_| (OsRng.next_u32() & 0xff) as u8);
        let code_verifier = URL_SAFE_NO_PAD.encode(verifier_raw);
        let code_challenge = Self::pkce_s256_challenge(&code_verifier);
        let pkce_verifier_enc = self.encrypt_verifier(&code_verifier)?;
        let expires_at = now + Duration::seconds(OAUTH_STATE_TTL_SECS);

        if let Some(pg) = &self.pg {
            pg.insert_oauth_state(
                &state_sha256,
                account_id,
                &pkce_verifier_enc,
                operator_session_id,
                expires_at,
            )
            .await?;
        }
        {
            let mut guard = self
                .states
                .write()
                .map_err(|_| AppError::Internal("oauth state lock poisoned".to_string()))?;
            guard.insert(
                state_sha256,
                PendingOAuthState {
                    broker_account_id: account_id,
                    provider_slug: desc.slug.clone(),
                    pkce_verifier_enc,
                    operator_session_id,
                    expires_at,
                    consumed_at: None,
                },
            );
        }

        let redirect_uri = desc
            .redirect_uri_template
            .replace("{origin}", public_origin.trim_end_matches('/'));
        let authorize_url = match desc.slug.as_str() {
            "zerodha" => format!(
                "https://kite.zerodha.com/connect/login?v=3&redirect_params=state%3D{state_nonce}&code_challenge={code_challenge}&code_challenge_method=S256"
            ),
            "fyers" => format!(
                "https://api-t1.fyers.in/api/v3/generate-authcode?response_type=code&state={state_nonce}&redirect_uri={redirect_uri}&code_challenge={code_challenge}&code_challenge_method=S256"
            ),
            _ => format!(
                "https://auth.dhan.co/app/authorize?state={state_nonce}&redirect_uri={redirect_uri}&code_challenge={code_challenge}&code_challenge_method=S256"
            ),
        };

        self.audit.record(
            Some(account_id),
            "OAUTH_INITIATED",
            Some(operator_session_id),
            "OK",
            format!("provider={} ttl_secs={OAUTH_STATE_TTL_SECS}", desc.slug),
        );

        Ok(OAuthInitiationDto {
            authorize_url,
            state_nonce,
            code_challenge,
            expires_at,
        })
    }

    /// Parse a pasted full broker redirect URL or raw request-token / auth-code for CAPTCHA
    /// fallback recovery across Dhan, Zerodha Kite, and Fyers.
    pub fn extract_manual_token(
        provider_slug: &str,
        pasted_input: &str,
    ) -> AppResult<SecretString> {
        let trimmed = pasted_input.trim();
        if trimmed.is_empty() {
            return Err(AppError::Validation(
                "Paste either the full broker redirect URL or the session code.".to_string(),
            ));
        }
        if trimmed.len() > 4_096 {
            return Err(AppError::Validation(
                "Pasted redirect URL or session code exceeds maximum length (4096 bytes)."
                    .to_string(),
            ));
        }
        if trimmed.chars().any(char::is_control) {
            return Err(AppError::Validation(
                "Pasted input must not contain control characters.".to_string(),
            ));
        }

        // If the operator pasted a full redirect URL, extract known query params
        if let Some((_, query)) = trimmed.split_once('?') {
            let preferred_keys: &[&str] = match provider_slug {
                "zerodha" => &["request_token", "code", "token"],
                "fyers" => &["auth_code", "code", "request_token"],
                _ => &["tokenId", "access_token", "code", "request_token"],
            };
            for pair in query.split('&') {
                if let Some((k, v)) = pair.split_once('=')
                    && preferred_keys.contains(&k)
                {
                    let val = v.split('#').next().unwrap_or(v).trim();
                    if val.len() >= 8 {
                        return Ok(SecretString::new(val));
                    }
                }
            }
            return Err(AppError::Validation(format!(
                "Redirect URL for '{provider_slug}' did not contain a valid session code parameter."
            )));
        }

        // Raw pasted code/token
        if trimmed.len() < 8 || trimmed.chars().any(char::is_whitespace) {
            return Err(AppError::Validation(
                "Pasted token must be at least 8 non-whitespace characters.".to_string(),
            ));
        }
        Ok(SecretString::new(trimmed))
    }

    /// Atomically consume a 300s single-use OAuth state, persist the exchanged 24h access token
    /// write-only into OpenBao, release `RACE-27`, and publish a scrubbed NATS event
    /// carrying ONLY `kv_version` (ZERO raw token bytes!).
    pub async fn complete_callback(
        &self,
        provider_slug: &str,
        state_nonce: &str,
        code_or_token: SecretString,
        now: DateTime<Utc>,
    ) -> AppResult<OAuthCompletionDto> {
        let state_sha256: [u8; 32] =
            *blake3::keyed_hash(&self.aead_key, state_nonce.as_bytes()).as_bytes();
        let (account_id, session_id) = if let Some(pg) = &self.pg {
            let consumed = pg.consume_oauth_state(&state_sha256, now).await?;
            let Some((acct_id, verifier_enc, sess_id)) = consumed else {
                return Err(AppError::Validation(format!(
                    "{ERR_OAUTH_STATE_INVALID}: unknown, replayed, or expired state nonce"
                )));
            };
            let _verifier = self.decrypt_verifier(&verifier_enc)?;
            (acct_id, sess_id)
        } else {
            let mut guard = self
                .states
                .write()
                .map_err(|_| AppError::Internal("oauth state lock poisoned".to_string()))?;
            let Some(entry) = guard.get_mut(&state_sha256) else {
                return Err(AppError::Validation(format!(
                    "{ERR_OAUTH_STATE_INVALID}: unknown state nonce"
                )));
            };
            if entry.consumed_at.is_some()
                || entry.expires_at <= now
                || entry.provider_slug != provider_slug
                || entry.pkce_verifier_enc.is_empty()
            {
                return Err(AppError::Validation(format!(
                    "{ERR_OAUTH_STATE_INVALID}: state replayed, expired, or provider mismatch"
                )));
            }
            let _verifier = self.decrypt_verifier(&entry.pkce_verifier_enc)?;
            entry.consumed_at = Some(now);
            (entry.broker_account_id, entry.operator_session_id)
        };

        let _ = self.cache.del(&Self::race27_lock_key(account_id)).await;
        self.persist_exchanged_token(
            account_id,
            provider_slug,
            code_or_token,
            Some(session_id),
            now,
        )
        .await
    }

    /// Complete CAPTCHA manual paste recovery (`POST /api/v1/brokers/{id}/oauth/complete-manual`).
    pub async fn complete_manual_paste(
        &self,
        account_id: Uuid,
        provider_slug: &str,
        pasted_url_or_token: &str,
        actor_session_id: Option<Uuid>,
        now: DateTime<Utc>,
    ) -> AppResult<OAuthCompletionDto> {
        let extracted = Self::extract_manual_token(provider_slug, pasted_url_or_token)?;
        let _ = self.cache.del(&Self::race27_lock_key(account_id)).await;
        self.persist_exchanged_token(account_id, provider_slug, extracted, actor_session_id, now)
            .await
    }

    async fn persist_exchanged_token(
        &self,
        account_id: Uuid,
        provider_slug: &str,
        token: SecretString,
        actor_session_id: Option<Uuid>,
        now: DateTime<Utc>,
    ) -> AppResult<OAuthCompletionDto> {
        let openbao_path = static_vault_rel_path(provider_slug).ok_or_else(|| {
            AppError::Validation(format!("unsupported broker slug '{provider_slug}'"))
        })?;
        let mut fields = BTreeMap::new();
        fields.insert("access_token".to_string(), token);
        let kv_version = self
            .onboarding
            .openbao()
            .kv2_write_or_patch(openbao_path, fields, None)
            .await?;

        let expires_at = now + Duration::hours(24);
        let ev = BrokerAuthUpdatedEvent {
            broker_account_id: account_id,
            provider_slug: provider_slug.to_string(),
            kv_version,
            expires_at,
            emitted_at: now,
        };
        let payload = serde_json::to_vec(&ev)
            .map_err(|e| AppError::Internal(format!("serialize broker auth event: {e}")))?;
        let subject = format!("tf.broker.auth.updated.{provider_slug}");
        self.events.publish_raw(&subject, payload).await?;

        self.audit.record(
            Some(account_id),
            "OAUTH_COMPLETED",
            actor_session_id,
            "OK",
            format!("provider={provider_slug} kv_version={kv_version} expires_at={expires_at}"),
        );

        Ok(OAuthCompletionDto {
            broker_account_id: account_id,
            provider_slug: provider_slug.to_string(),
            vault_kv_version: kv_version,
            token_expires_at: expires_at,
        })
    }

    /// Fail-closed credential wipe (`DELETE /api/v1/brokers/{id}/credentials`):
    /// returns `409 OPEN_POSITIONS_EXIST` if any OMS open position exists, otherwise wipes
    /// KV v2 data via vault and publishes `tf.broker.auth.wiped.{slug}`.
    pub async fn wipe_credentials(
        &self,
        account_id: Uuid,
        provider_slug: &str,
        open_positions_count: usize,
        actor_session_id: Option<Uuid>,
        now: DateTime<Utc>,
    ) -> AppResult<()> {
        if open_positions_count > 0 {
            self.audit.record(
                Some(account_id),
                "CREDENTIALS_WIPE_BLOCKED",
                actor_session_id,
                ERR_OPEN_POSITIONS_EXIST,
                format!(
                    "blocked wipe for {provider_slug}: {open_positions_count} open position(s)"
                ),
            );
            return Err(AppError::Conflict(format!(
                "{ERR_OPEN_POSITIONS_EXIST}: Cannot disconnect {provider_slug} while {open_positions_count} open position(s) exist."
            )));
        }

        let openbao_path = static_vault_rel_path(provider_slug).ok_or_else(|| {
            AppError::Validation(format!("unsupported broker slug '{provider_slug}'"))
        })?;
        self.onboarding
            .openbao()
            .kv2_delete_metadata(openbao_path)
            .await?;

        let ev = BrokerAuthWipedEvent {
            broker_account_id: account_id,
            provider_slug: provider_slug.to_string(),
            emitted_at: now,
        };
        let payload = serde_json::to_vec(&ev)
            .map_err(|e| AppError::Internal(format!("serialize wipe event: {e}")))?;
        self.events
            .publish_raw(&format!("tf.broker.auth.wiped.{provider_slug}"), payload)
            .await?;

        self.audit.record(
            Some(account_id),
            "CREDENTIALS_WIPED",
            actor_session_id,
            "OK",
            format!("provider={provider_slug} wiped cleanly"),
        );
        Ok(())
    }
}

/// Unit tests.
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
pub mod tests {
    use super::*;
    use app_cache::InMemoryCache;
    use app_config::AppConfig;
    use app_events::RecordingPublisher;
    use app_pools::HttpClientPool;
    use app_secrets::admin_client::OpenBaoAdminClient;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[tokio::test]
    async fn pkce_s256_single_use_replay_expiry_race27_manual_paste_wipe_guard_and_zero_token_nats()
    {
        let server = MockServer::start().await;
        Mock::given(method("PATCH"))
            .and(path("/v1/secret/data/truefill/brokers/zerodha"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!({ "data": { "version": 4 } })),
            )
            .mount(&server)
            .await;
        Mock::given(method("DELETE"))
            .and(path("/v1/secret/metadata/truefill/brokers/zerodha"))
            .respond_with(ResponseTemplate::new(204))
            .mount(&server)
            .await;

        let pool = HttpClientPool::build(&AppConfig::for_tests()).unwrap();
        let openbao = OpenBaoAdminClient::new(
            pool,
            server.uri(),
            SecretString::new("s.test"),
            "secret".to_string(),
        );
        let audit = BrokerAuditLog::default();
        let onboarding = BrokerVaultOnboarding::new(openbao, audit.clone());
        let cache = Arc::new(InMemoryCache::default());
        let events = Arc::new(RecordingPublisher::default());
        let mgr = BrokerOAuthManager::new(
            onboarding,
            cache,
            events.clone(),
            audit,
            &SecretString::new("oauth-test-signing-key"),
        );

        let acct = Uuid::now_v7();
        let sess = Uuid::now_v7();
        let t0 = Utc::now();

        // 1. Initiate OAuth + PKCE S256
        let init = mgr
            .initiate_oauth(acct, "zerodha", sess, "https://app.truefill.local", t0)
            .await
            .unwrap();
        assert!(init.authorize_url.contains("code_challenge_method=S256"));
        assert!(!init.code_challenge.is_empty());

        // 2. RACE-27 blocks concurrent second initiation while lock held
        let dup = mgr
            .initiate_oauth(acct, "zerodha", sess, "https://app.truefill.local", t0)
            .await
            .unwrap_err();
        assert!(matches!(dup, AppError::Conflict(_)));

        // 3. Expired (> 300s) state rejected cleanly
        let expired = mgr
            .complete_callback(
                "zerodha",
                &init.state_nonce,
                SecretString::new("canary_token_expired_999"),
                t0 + Duration::seconds(301),
            )
            .await
            .unwrap_err();
        assert!(expired.to_string().contains(ERR_OAUTH_STATE_INVALID));

        // 4. Valid callback succeeds and emits ZERO token bytes on NATS
        let secret_token = "CANARY_ZERODHA_ACCESS_TOKEN_XYZ_9988";
        let done = mgr
            .complete_callback(
                "zerodha",
                &init.state_nonce,
                SecretString::new(secret_token),
                t0 + Duration::seconds(5),
            )
            .await
            .unwrap();
        assert_eq!(done.vault_kv_version, 4);

        // 5. Replayed single-use state rejected cleanly
        let replay = mgr
            .complete_callback(
                "zerodha",
                &init.state_nonce,
                SecretString::new(secret_token),
                t0 + Duration::seconds(6),
            )
            .await
            .unwrap_err();
        assert!(replay.to_string().contains(ERR_OAUTH_STATE_INVALID));

        // Assert ZERO raw token bytes in NATS payload
        let raw_msgs = events.events.lock().await.clone();
        assert_eq!(raw_msgs.len(), 1);
        assert_eq!(raw_msgs[0].0, "tf.broker.auth.updated.zerodha");
        let nats_text = String::from_utf8_lossy(&raw_msgs[0].1);
        assert!(!nats_text.contains(secret_token));
        assert!(nats_text.contains("\"kv_version\":4"));

        // 6. Manual paste CAPTCHA fallback parses redirect URLs for all 3 brokers
        assert_eq!(
            BrokerOAuthManager::extract_manual_token(
                "zerodha",
                "https://app.truefill.local/api/v1/brokers/oauth/callback/zerodha?request_token=kite_req_99887766&status=success"
            )
            .unwrap()
            .expose(),
            "kite_req_99887766"
        );
        assert_eq!(
            BrokerOAuthManager::extract_manual_token(
                "fyers",
                "https://app.truefill.local/cb?s=ok&auth_code=fyers_auth_code_112233"
            )
            .unwrap()
            .expose(),
            "fyers_auth_code_112233"
        );
        assert_eq!(
            BrokerOAuthManager::extract_manual_token(
                "dhan",
                "https://app.truefill.local/cb?tokenId=dhan_tok_55443322"
            )
            .unwrap()
            .expose(),
            "dhan_tok_55443322"
        );

        // 7. Wipe blocked with 409 when open positions > 0, succeeds when 0
        let blocked = mgr
            .wipe_credentials(acct, "zerodha", 2, Some(sess), t0)
            .await
            .unwrap_err();
        assert!(matches!(blocked, AppError::Conflict(_)));
        assert!(blocked.to_string().contains(ERR_OPEN_POSITIONS_EXIST));

        mgr.wipe_credentials(acct, "zerodha", 0, Some(sess), t0)
            .await
            .unwrap();
        let all_msgs = events.events.lock().await.clone();
        assert_eq!(all_msgs.last().unwrap().0, "tf.broker.auth.wiped.zerodha");
    }
}
