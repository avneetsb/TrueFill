//! OpenBao KV v2 broker credential & `24 h` session manager with strict anti-CAPTCHA
//! zero-retry `ManualAuthRequired` transition (`tf-p1-f4-t4`).

pub mod totp;

use crate::auth::totp::{
    DEFAULT_TOTP_MIN_REMAINING_SEC, TotpClock, TotpError, generate_totp_with_boundary_guard,
};
use app_core::SecretString;
use app_notify::dispatcher::{AlertDispatcher, AlertSeverity, ScrubbedAlert};
use async_trait::async_trait;
use chrono::{DateTime, Duration as ChronoDuration, Utc};
use std::collections::HashMap;
use std::sync::Arc;
use tf_core::BrokerId;
use thiserror::Error;
use tokio::sync::RwLock;
use uuid::Uuid;

/// Default maximum automated login retries on transient 5xx (`TF_BROKER_AUTH_MAX_AUTO_RETRIES = 2`).
pub const DEFAULT_AUTH_MAX_AUTO_RETRIES: u8 = 2;

/// Static broker credentials loaded strictly from OpenBao `secret/truefill/broker/brokers/{id}`.
///
/// Every sensitive field is wrapped in [`SecretString`] (`ZeroizeOnDrop`, `ARCH-10`).
#[derive(Clone)]
pub struct BrokerCredentials {
    /// Target broker account UUID.
    pub broker_account_id: Uuid,
    /// Segment-locked broker enum (`Dhan=1`, `Zerodha=2`, `Fyers=3`).
    pub broker_id: BrokerId,
    /// Broker client code / login ID.
    pub client_code: String,
    /// Broker API key (`SecretString`).
    pub api_key: SecretString,
    /// Broker API secret (`SecretString`).
    pub api_secret: SecretString,
    /// Login password or MPIN (`SecretString`).
    pub password: SecretString,
    /// Base32 RFC 6238 TOTP seed (`SecretString`).
    pub totp_seed: SecretString,
    /// Registered OAuth redirect URI.
    pub redirect_uri: String,
}

/// Active `24 h` broker session artifact persisted at `secret/truefill/broker/sessions/{id}`.
#[derive(Clone)]
pub struct BrokerSessionArtifact {
    /// Broker account UUID.
    pub broker_account_id: Uuid,
    /// Broker identifier.
    pub broker_id: BrokerId,
    /// Active access token (`SecretString`).
    pub access_token: SecretString,
    /// Optional refresh token (`SecretString`).
    pub refresh_token: Option<SecretString>,
    /// Expiry timestamp (`+24 h` UTC).
    pub expires_at_utc: DateTime<Utc>,
}

/// Operational state of a broker's daily authentication flow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BrokerAuthState {
    /// Session valid and ready for routing.
    Online {
        /// Session expiration timestamp (UTC).
        expires_at_utc: DateTime<Utc>,
    },
    /// CAPTCHA, HTTP `403`, or retry exhaustion triggered; broker stays `OFFLINE` until operator
    /// completes the one-click UI OAuth handoff.
    ManualAuthRequired {
        /// Safe, scrubbed reason string.
        reason: String,
        /// One-click TrueFill UI OAuth handoff path (`/api/v1/brokers/{id}/manual-auth`).
        handoff_url: String,
    },
    /// OpenBao sealed or unreachable (fail-closed).
    FailedClosed(String),
}

/// Errors returned by broker authentication and OpenBao vault ports.
#[derive(Debug, Error)]
pub enum BrokerAuthError {
    /// OpenBao vault is sealed, unreachable, or missing required credential path.
    #[error("openbao vault error: {0}")]
    Vault(String),
    /// TOTP generation failed.
    #[error("totp error: {0}")]
    Totp(#[from] TotpError),
    /// Upstream broker rejected auth with CAPTCHA/anti-bot or HTTP 403.
    #[error("captcha or anti-bot challenge detected ({0})")]
    CaptchaChallenge(String),
    /// Transient broker auth HTTP 5xx or network error.
    #[error("transient broker auth failure: {0}")]
    Transient(String),
}

/// Port reading static credentials and saving `24 h` sessions in OpenBao KV v2.
#[async_trait]
pub trait BrokerSecretStore: Send + Sync {
    /// Load static credentials from `secret/truefill/broker/brokers/{broker_account_id}`.
    async fn load_credentials(
        &self,
        broker_account_id: Uuid,
    ) -> Result<BrokerCredentials, BrokerAuthError>;

    /// Persist a newly issued `24 h` session artifact to `secret/truefill/broker/sessions/{broker_account_id}`.
    async fn save_session(&self, session: &BrokerSessionArtifact) -> Result<(), BrokerAuthError>;

    /// Load an active session artifact if present.
    async fn load_session(
        &self,
        broker_account_id: Uuid,
    ) -> Result<Option<BrokerSessionArtifact>, BrokerAuthError>;
}

/// In-memory [`BrokerSecretStore`] for deterministic unit tests.
#[derive(Default, Clone)]
pub struct InMemoryBrokerSecretStore {
    creds: Arc<RwLock<HashMap<Uuid, BrokerCredentials>>>,
    sessions: Arc<RwLock<HashMap<Uuid, BrokerSessionArtifact>>>,
}

impl InMemoryBrokerSecretStore {
    /// Seed credentials for a test broker account.
    pub async fn put_credentials(&self, creds: BrokerCredentials) {
        self.creds
            .write()
            .await
            .insert(creds.broker_account_id, creds);
    }
}

#[async_trait]
impl BrokerSecretStore for InMemoryBrokerSecretStore {
    async fn load_credentials(
        &self,
        broker_account_id: Uuid,
    ) -> Result<BrokerCredentials, BrokerAuthError> {
        self.creds
            .read()
            .await
            .get(&broker_account_id)
            .cloned()
            .ok_or_else(|| {
                BrokerAuthError::Vault(format!(
                    "secret/truefill/broker/brokers/{broker_account_id} not found"
                ))
            })
    }

    async fn save_session(&self, session: &BrokerSessionArtifact) -> Result<(), BrokerAuthError> {
        self.sessions
            .write()
            .await
            .insert(session.broker_account_id, session.clone());
        Ok(())
    }

    async fn load_session(
        &self,
        broker_account_id: Uuid,
    ) -> Result<Option<BrokerSessionArtifact>, BrokerAuthError> {
        Ok(self.sessions.read().await.get(&broker_account_id).cloned())
    }
}

/// Raw broker auth HTTP response inspected for anti-CAPTCHA markers before parsing tokens.
#[derive(Clone)]
pub struct AuthExchangeResponse {
    /// HTTP status code returned by broker auth endpoint.
    pub status_code: u16,
    /// Response body (HTML challenge or JSON token envelope).
    pub body: String,
    /// Parsed access token if authentication succeeded (`SecretString`).
    pub access_token: Option<SecretString>,
    /// Optional refresh token (`SecretString`).
    pub refresh_token: Option<SecretString>,
}

/// Port executing the broker-specific login HTTP exchange (strictly routed via Envoy in prod).
#[async_trait]
pub trait BrokerAuthTransport: Send + Sync {
    /// Submit automated credentials + freshly generated 6-digit RFC 6238 OTP.
    async fn authenticate_with_totp(
        &self,
        creds: &BrokerCredentials,
        otp: &SecretString,
    ) -> Result<AuthExchangeResponse, BrokerAuthError>;
}

/// Detect Cloudflare, Turnstile, reCAPTCHA, hCaptcha, or HTTP `403` anti-bot gates.
///
/// TrueFill NEVER attempts to solve, click through, or retry past any CAPTCHA or anti-bot gate.
#[must_use]
pub fn detect_captcha_or_antibot(status_code: u16, body: &str) -> Option<&'static str> {
    if status_code == 403 {
        return Some("http_403_forbidden");
    }
    let lower = body.to_ascii_lowercase();
    let markers: [(&str, &str); 7] = [
        ("cf-turnstile", "cloudflare_turnstile"),
        ("challenges.cloudflare.com", "cloudflare_challenge"),
        ("just a moment...", "cloudflare_interstitial"),
        ("g-recaptcha", "google_recaptcha"),
        ("recaptcha/api", "google_recaptcha"),
        ("h-captcha", "hcaptcha_challenge"),
        ("verify you are human", "anti_bot_human_check"),
    ];
    for (needle, label) in markers {
        if lower.contains(needle) {
            return Some(label);
        }
    }
    None
}

/// Orchestrates daily automated broker authentication with strict anti-CAPTCHA zero-retry
/// manual handoff and `P0` alerting.
pub struct BrokerAuthManager {
    secrets: Arc<dyn BrokerSecretStore>,
    transport: Arc<dyn BrokerAuthTransport>,
    clock: Arc<dyn TotpClock>,
    dispatcher: Option<Arc<AlertDispatcher>>,
    max_auto_retries: u8,
    totp_min_remaining_sec: u64,
}

impl BrokerAuthManager {
    /// Construct a broker authentication manager.
    #[must_use]
    pub fn new(
        secrets: Arc<dyn BrokerSecretStore>,
        transport: Arc<dyn BrokerAuthTransport>,
        clock: Arc<dyn TotpClock>,
        dispatcher: Option<Arc<AlertDispatcher>>,
    ) -> Self {
        Self {
            secrets,
            transport,
            clock,
            dispatcher,
            max_auto_retries: DEFAULT_AUTH_MAX_AUTO_RETRIES,
            totp_min_remaining_sec: DEFAULT_TOTP_MIN_REMAINING_SEC,
        }
    }

    /// Authenticate `broker_account_id` using OpenBao KV v2 credentials + RFC 6238 TOTP.
    ///
    /// - Reuses an existing unexpired session if still valid for `> 10 min`.
    /// - On CAPTCHA / Cloudflare / Turnstile / HTTP `403`: performs **0 further retries**,
    ///   transitions immediately to [`BrokerAuthState::ManualAuthRequired`], and emits a Alerting `P0`
    ///   alert with the one-click UI handoff URL (`/api/v1/brokers/{id}/manual-auth`).
    /// - On transient `5xx`: retries up to `max_auto_retries` (`2`), then transitions to
    ///   `ManualAuthRequired` + Alerting `P0`.
    pub async fn ensure_session(&self, broker_account_id: Uuid) -> BrokerAuthState {
        if let Ok(Some(existing)) = self.secrets.load_session(broker_account_id).await
            && existing.expires_at_utc > Utc::now() + ChronoDuration::minutes(10)
        {
            return BrokerAuthState::Online {
                expires_at_utc: existing.expires_at_utc,
            };
        }

        let creds = match self.secrets.load_credentials(broker_account_id).await {
            Ok(c) => c,
            Err(err) => return BrokerAuthState::FailedClosed(err.to_string()),
        };

        let handoff_url = format!("/api/v1/brokers/{broker_account_id}/manual-auth");
        let max_attempts = self.max_auto_retries.max(1);

        for attempt in 1..=max_attempts {
            let otp = match generate_totp_with_boundary_guard(
                &creds.totp_seed,
                self.clock.as_ref(),
                self.totp_min_remaining_sec,
            )
            .await
            {
                Ok((code, _slept)) => code,
                Err(err) => return BrokerAuthState::FailedClosed(err.to_string()),
            };

            match self.transport.authenticate_with_totp(&creds, &otp).await {
                Ok(resp) => {
                    if let Some(marker) = detect_captcha_or_antibot(resp.status_code, &resp.body) {
                        // Strict zero-retry anti-CAPTCHA rule: abort loop immediately.
                        let reason = format!(
                            "anti_bot_detected:{marker} (0 retries attempted; manual OAuth required)"
                        );
                        self.emit_manual_auth_p0(
                            creds.broker_id,
                            broker_account_id,
                            &reason,
                            &handoff_url,
                        )
                        .await;
                        return BrokerAuthState::ManualAuthRequired {
                            reason,
                            handoff_url,
                        };
                    }

                    if (200..300).contains(&resp.status_code)
                        && let Some(token) = resp.access_token
                    {
                        let expires_at_utc = Utc::now() + ChronoDuration::hours(24);
                        let session = BrokerSessionArtifact {
                            broker_account_id,
                            broker_id: creds.broker_id,
                            access_token: token,
                            refresh_token: resp.refresh_token,
                            expires_at_utc,
                        };
                        if let Err(err) = self.secrets.save_session(&session).await {
                            return BrokerAuthState::FailedClosed(err.to_string());
                        }
                        return BrokerAuthState::Online { expires_at_utc };
                    }

                    if attempt == max_attempts {
                        let reason = format!(
                            "auth_exhausted_after_{attempt}_attempts:status={}",
                            resp.status_code
                        );
                        self.emit_manual_auth_p0(
                            creds.broker_id,
                            broker_account_id,
                            &reason,
                            &handoff_url,
                        )
                        .await;
                        return BrokerAuthState::ManualAuthRequired {
                            reason,
                            handoff_url,
                        };
                    }
                }
                Err(BrokerAuthError::CaptchaChallenge(marker)) => {
                    let reason = format!("anti_bot_detected:{marker} (0 retries)");
                    self.emit_manual_auth_p0(
                        creds.broker_id,
                        broker_account_id,
                        &reason,
                        &handoff_url,
                    )
                    .await;
                    return BrokerAuthState::ManualAuthRequired {
                        reason,
                        handoff_url,
                    };
                }
                Err(err) => {
                    if attempt == max_attempts {
                        let reason = format!("auth_exhausted_after_{attempt}_attempts:{err}");
                        self.emit_manual_auth_p0(
                            creds.broker_id,
                            broker_account_id,
                            &reason,
                            &handoff_url,
                        )
                        .await;
                        return BrokerAuthState::ManualAuthRequired {
                            reason,
                            handoff_url,
                        };
                    }
                }
            }
        }

        BrokerAuthState::ManualAuthRequired {
            reason: "auth_exhausted".to_string(),
            handoff_url,
        }
    }

    /// Complete operator-initiated manual OAuth callback (`POST /api/v1/brokers/{id}/manual-auth`).
    pub async fn complete_manual_oauth(
        &self,
        broker_account_id: Uuid,
        broker_id: BrokerId,
        access_token: SecretString,
        refresh_token: Option<SecretString>,
    ) -> Result<BrokerAuthState, BrokerAuthError> {
        let expires_at_utc = Utc::now() + ChronoDuration::hours(24);
        let session = BrokerSessionArtifact {
            broker_account_id,
            broker_id,
            access_token,
            refresh_token,
            expires_at_utc,
        };
        self.secrets.save_session(&session).await?;
        Ok(BrokerAuthState::Online { expires_at_utc })
    }

    async fn emit_manual_auth_p0(
        &self,
        broker_id: BrokerId,
        broker_account_id: Uuid,
        reason: &str,
        handoff_url: &str,
    ) {
        if let Some(dispatcher) = &self.dispatcher {
            let alert = ScrubbedAlert::from_raw(
                "BROKER_AUTH_FAIL_PRE_0905",
                "BROKER",
                AlertSeverity::P0,
                Some(format!("broker-auth:{broker_account_id}")),
                true,
                &format!("Manual OAuth required for {broker_id:?}"),
                &format!(
                    "Broker {broker_id:?} ({broker_account_id}) transitioned to ManualAuthRequired: {reason}. Complete login at {handoff_url}"
                ),
            );
            let _ = dispatcher.dispatch(alert, false).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_notify::channels::LoopbackEmailAdapter;
    use app_notify::dispatcher::{DispatcherConfig, InMemoryNotificationStore};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    struct FixedClock(u64);

    #[async_trait]
    impl TotpClock for FixedClock {
        fn now_utc_secs(&self) -> Result<u64, TotpError> {
            Ok(self.0)
        }

        async fn sleep(&self, _duration: Duration) {}
    }

    struct CaptchaTransport {
        calls: AtomicUsize,
        status: u16,
        html: String,
    }

    #[async_trait]
    impl BrokerAuthTransport for CaptchaTransport {
        async fn authenticate_with_totp(
            &self,
            _creds: &BrokerCredentials,
            _otp: &SecretString,
        ) -> Result<AuthExchangeResponse, BrokerAuthError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            Ok(AuthExchangeResponse {
                status_code: self.status,
                body: self.html.clone(),
                access_token: None,
                refresh_token: None,
            })
        }
    }

    #[tokio::test]
    async fn anti_captcha_zero_retry_handoff() {
        let store = Arc::new(InMemoryBrokerSecretStore::default());
        let acct_id = Uuid::now_v7();
        store
            .put_credentials(BrokerCredentials {
                broker_account_id: acct_id,
                broker_id: BrokerId::Zerodha,
                client_code: "TF0001".to_string(),
                api_key: SecretString::new("k_synthetic_12345"),
                api_secret: SecretString::new("s_synthetic_67890"),
                password: SecretString::new("p_synthetic_pass"),
                totp_seed: SecretString::new("GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ"),
                redirect_uri: "https://truefill.local/callback".to_string(),
            })
            .await;

        let transport = Arc::new(CaptchaTransport {
            calls: AtomicUsize::new(0),
            status: 200,
            html: "<html><div class=\"cf-turnstile\">Just a moment...</div></html>".to_string(),
        });
        let notif_store = Arc::new(InMemoryNotificationStore::default());
        let dispatcher = Arc::new(AlertDispatcher::new(
            notif_store.clone(),
            vec![Arc::new(LoopbackEmailAdapter::new("owner@truefill.local"))],
            DispatcherConfig::default(),
        ));

        let mgr = BrokerAuthManager::new(
            store.clone(),
            transport.clone(),
            Arc::new(FixedClock(1_700_000_010)),
            Some(dispatcher),
        );

        let state = mgr.ensure_session(acct_id).await;
        // Strictly 1 attempt (0 retries on CAPTCHA detection).
        assert_eq!(transport.calls.load(Ordering::SeqCst), 1);
        assert!(matches!(
            state,
            BrokerAuthState::ManualAuthRequired { ref handoff_url, .. }
                if handoff_url == &format!("/api/v1/brokers/{acct_id}/manual-auth")
        ));

        // P0 alert was emitted containing the one-click UI handoff URL.
        let alerts = notif_store.notifications().await;
        assert_eq!(alerts.len(), 1);
        assert_eq!(alerts[0].severity, AlertSeverity::P0);
        assert_eq!(alerts[0].event_code, "BROKER_AUTH_FAIL_PRE_0905");
        assert!(
            alerts[0]
                .body_md_redacted
                .as_str()
                .contains(&format!("/api/v1/brokers/{acct_id}/manual-auth"))
        );

        // Operator manual OAuth completion promotes broker to Online without restart.
        let online = mgr
            .complete_manual_oauth(
                acct_id,
                BrokerId::Zerodha,
                SecretString::new("session_manual_ok_123456"),
                None,
            )
            .await
            .expect("manual oauth saves");
        assert!(matches!(online, BrokerAuthState::Online { .. }));
    }
}
