//! C12 outbound notification channel adapters (`Telegram`, `PwaPush`, `Ntfy`, `EmailSmtp`)
//! strictly accepting [`crate::scrubber::RedactedText`] payloads over [`app_pools::HttpClientPool`].

use crate::dispatcher::{ChannelDeliveryError, DeliveryChannel, ScrubbedAlert};
use app_core::SecretString;
use app_pools::{HttpClientPool, validate_external_url_with_proxy};
use async_trait::async_trait;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Mutex;

/// Hexagonal outbound delivery port requiring pre-scrubbed [`ScrubbedAlert`] (`RedactedText`).
#[async_trait]
pub trait ChannelAdapter: Send + Sync {
    /// Target channel identity.
    fn channel(&self) -> DeliveryChannel;

    /// Deliver `alert` within `timeout`, returning an optional provider message ID on success.
    async fn deliver(
        &self,
        alert: &ScrubbedAlert,
        timeout: Duration,
    ) -> Result<Option<String>, ChannelDeliveryError>;
}

/// Telegram Bot API HTTP adapter built strictly on [`HttpClientPool`].
#[derive(Clone)]
pub struct HttpTelegramAdapter {
    http: HttpClientPool,
    endpoint_url: String,
    bot_token: SecretString,
    chat_id: i64,
    require_https: bool,
    allow_loopback: bool,
}

impl HttpTelegramAdapter {
    /// Construct a Telegram adapter targeting `endpoint_url` (e.g. `https://api.telegram.org`).
    #[must_use]
    pub fn new(
        http: HttpClientPool,
        endpoint_url: impl Into<String>,
        bot_token: SecretString,
        chat_id: i64,
    ) -> Self {
        Self {
            http,
            endpoint_url: endpoint_url.into(),
            bot_token,
            chat_id,
            require_https: true,
            allow_loopback: false,
        }
    }

    /// Permit loopback HTTP endpoints strictly for local integration testing (`wiremock`).
    #[must_use]
    pub const fn with_loopback_for_tests(mut self) -> Self {
        self.require_https = false;
        self.allow_loopback = true;
        self
    }
}

#[async_trait]
impl ChannelAdapter for HttpTelegramAdapter {
    fn channel(&self) -> DeliveryChannel {
        DeliveryChannel::Telegram
    }

    async fn deliver(
        &self,
        alert: &ScrubbedAlert,
        timeout: Duration,
    ) -> Result<Option<String>, ChannelDeliveryError> {
        let base = self.endpoint_url.trim_end_matches('/');
        let target = if self.allow_loopback {
            format!("{base}/sendMessage")
        } else {
            format!("{base}/bot{}/sendMessage", self.bot_token.expose())
        };
        let (client, parsed) =
            resolve_client(&self.http, &target, self.require_https, self.allow_loopback).await?;
        let payload = serde_json::json!({
            "chat_id": self.chat_id,
            "text": format!("[{:?}] {}\n{}", alert.severity, alert.title.as_str(), alert.body.as_str()),
            "notif_id": alert.notif_id,
            "event_code": alert.event_code,
        });
        let resp = client
            .post(parsed)
            .timeout(timeout)
            .json(&payload)
            .send()
            .await
            .map_err(map_reqwest_err)?;
        classify_response(resp).await
    }
}

/// Web Push / PWA Push HTTP relay adapter built strictly on [`HttpClientPool`].
#[derive(Clone)]
pub struct HttpPwaPushAdapter {
    http: HttpClientPool,
    endpoint_url: String,
    vapid_auth_secret: Option<SecretString>,
    require_https: bool,
    allow_loopback: bool,
}

impl HttpPwaPushAdapter {
    /// Construct a PWA Push adapter targeting `endpoint_url`.
    #[must_use]
    pub fn new(
        http: HttpClientPool,
        endpoint_url: impl Into<String>,
        vapid_auth_secret: Option<SecretString>,
    ) -> Self {
        Self {
            http,
            endpoint_url: endpoint_url.into(),
            vapid_auth_secret,
            require_https: true,
            allow_loopback: false,
        }
    }

    /// Permit loopback HTTP endpoints strictly for local integration testing (`wiremock`).
    #[must_use]
    pub const fn with_loopback_for_tests(mut self) -> Self {
        self.require_https = false;
        self.allow_loopback = true;
        self
    }
}

#[async_trait]
impl ChannelAdapter for HttpPwaPushAdapter {
    fn channel(&self) -> DeliveryChannel {
        DeliveryChannel::PwaPush
    }

    async fn deliver(
        &self,
        alert: &ScrubbedAlert,
        timeout: Duration,
    ) -> Result<Option<String>, ChannelDeliveryError> {
        let (client, parsed) = resolve_client(
            &self.http,
            &self.endpoint_url,
            self.require_https,
            self.allow_loopback,
        )
        .await?;
        let mut req = client
            .post(parsed)
            .timeout(timeout)
            .json(&serde_json::json!({
                "notif_id": alert.notif_id,
                "severity": alert.severity.as_label(),
                "event_code": alert.event_code,
                "title": alert.title.as_str(),
                "body": alert.body.as_str(),
            }));
        if let Some(secret) = &self.vapid_auth_secret {
            req = req.header("X-Vapid-Auth", secret.expose());
        }
        let resp = req.send().await.map_err(map_reqwest_err)?;
        classify_response(resp).await
    }
}

/// `ntfy` HTTP backup push adapter built strictly on [`HttpClientPool`].
#[derive(Clone)]
pub struct HttpNtfyAdapter {
    http: HttpClientPool,
    topic_url: String,
    require_https: bool,
    allow_loopback: bool,
}

impl HttpNtfyAdapter {
    /// Construct an `ntfy` backup push adapter.
    #[must_use]
    pub fn new(http: HttpClientPool, topic_url: impl Into<String>) -> Self {
        Self {
            http,
            topic_url: topic_url.into(),
            require_https: true,
            allow_loopback: false,
        }
    }

    /// Permit loopback HTTP endpoints strictly for local integration testing (`wiremock`).
    #[must_use]
    pub const fn with_loopback_for_tests(mut self) -> Self {
        self.require_https = false;
        self.allow_loopback = true;
        self
    }
}

#[async_trait]
impl ChannelAdapter for HttpNtfyAdapter {
    fn channel(&self) -> DeliveryChannel {
        DeliveryChannel::Ntfy
    }

    async fn deliver(
        &self,
        alert: &ScrubbedAlert,
        timeout: Duration,
    ) -> Result<Option<String>, ChannelDeliveryError> {
        let (client, parsed) = resolve_client(
            &self.http,
            &self.topic_url,
            self.require_https,
            self.allow_loopback,
        )
        .await?;
        let title: String = alert
            .title
            .as_str()
            .chars()
            .filter(|c| c.is_ascii() && !matches!(c, '\r' | '\n'))
            .take(180)
            .collect();
        let resp = client
            .post(parsed)
            .timeout(timeout)
            .header("Title", title)
            .header("Priority", alert.severity.ntfy_priority())
            .body(alert.body.as_str().to_string())
            .send()
            .await
            .map_err(map_reqwest_err)?;
        classify_response(resp).await
    }
}

/// Captured loopback email message recorded by [`LoopbackEmailAdapter`].
#[derive(Debug, Clone)]
pub struct CapturedEmail {
    /// Target recipient address.
    pub to: String,
    /// Redacted subject line.
    pub subject: String,
    /// Redacted message body.
    pub body: String,
}

/// Loopback/in-process SMTP fallback adapter recording redacted emails for failover and tests.
#[derive(Clone)]
pub struct LoopbackEmailAdapter {
    recipient: String,
    sent: Arc<Mutex<Vec<CapturedEmail>>>,
}

impl LoopbackEmailAdapter {
    /// Construct a loopback email adapter targeting `recipient`.
    #[must_use]
    pub fn new(recipient: impl Into<String>) -> Self {
        Self {
            recipient: recipient.into(),
            sent: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// Snapshot all delivered loopback emails.
    pub async fn captured(&self) -> Vec<CapturedEmail> {
        self.sent.lock().await.clone()
    }
}

#[async_trait]
impl ChannelAdapter for LoopbackEmailAdapter {
    fn channel(&self) -> DeliveryChannel {
        DeliveryChannel::EmailSmtp
    }

    async fn deliver(
        &self,
        alert: &ScrubbedAlert,
        _timeout: Duration,
    ) -> Result<Option<String>, ChannelDeliveryError> {
        let mut guard = self.sent.lock().await;
        guard.push(CapturedEmail {
            to: self.recipient.clone(),
            subject: format!("[{}] {}", alert.severity.as_label(), alert.title.as_str()),
            body: alert.body.as_str().to_string(),
        });
        Ok(Some(format!("smtp-local-{}", alert.notif_id)))
    }
}

async fn resolve_client<'a>(
    http: &'a HttpClientPool,
    raw_url: &str,
    require_https: bool,
    allow_loopback: bool,
) -> Result<(&'a reqwest::Client, reqwest::Url), ChannelDeliveryError> {
    if allow_loopback {
        let parsed = reqwest::Url::parse(raw_url.trim())
            .map_err(|e| ChannelDeliveryError::PermanentFail(format!("invalid url: {e}")))?;
        Ok((http.client(), parsed))
    } else {
        let parsed = validate_external_url_with_proxy(raw_url, require_https, http.is_proxied())
            .await
            .map_err(|e| ChannelDeliveryError::PermanentFail(e.to_string()))?;
        Ok((http.external_client(), parsed))
    }
}

fn map_reqwest_err(err: reqwest::Error) -> ChannelDeliveryError {
    if err.is_timeout() {
        ChannelDeliveryError::Timeout(err.to_string())
    } else {
        ChannelDeliveryError::HttpError(err.to_string())
    }
}

async fn classify_response(
    resp: reqwest::Response,
) -> Result<Option<String>, ChannelDeliveryError> {
    let status = resp.status();
    if status.is_success() {
        let msg_id = resp
            .headers()
            .get("x-message-id")
            .and_then(|v| v.to_str().ok())
            .map(ToString::to_string);
        return Ok(msg_id);
    }
    if status.as_u16() == 429 {
        return Err(ChannelDeliveryError::RateLimited(format!("HTTP {status}")));
    }
    Err(ChannelDeliveryError::HttpError(format!("HTTP {status}")))
}
