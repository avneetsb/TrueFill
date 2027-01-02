#![allow(clippy::large_futures)]
//! Two-way Telegram Bot webhook routes (`POST /webhooks/v1/telegram` and backward-compatible
//! alias `POST /api/v1/webhooks/telegram`, `tf-p1-f3-t5`).

use crate::AppState;
use app_http::ApiError;
use app_notify::two_way::{
    TelegramChat, TelegramMessage, TelegramUpdate, TelegramUser, TelegramWebhookOutcome,
};
use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

/// OpenAPI schema for inbound Telegram Bot chat metadata.
#[derive(Debug, Clone, Deserialize, Serialize, ToSchema)]
pub(crate) struct TelegramChatDto {
    /// Numeric `i64` Telegram chat ID.
    pub(crate) id: i64,
}

/// OpenAPI schema for inbound Telegram Bot user metadata.
#[derive(Debug, Clone, Deserialize, Serialize, ToSchema)]
pub(crate) struct TelegramUserDto {
    /// Numeric `i64` Telegram user ID.
    pub(crate) id: i64,
}

/// OpenAPI schema for inbound Telegram Bot message payload.
#[derive(Debug, Clone, Deserialize, Serialize, ToSchema)]
pub(crate) struct TelegramMessageDto {
    /// Chat descriptor.
    pub(crate) chat: TelegramChatDto,
    /// Optional sender descriptor.
    pub(crate) from: Option<TelegramUserDto>,
    /// Text message / command string.
    #[serde(default)]
    pub(crate) text: Option<String>,
}

/// OpenAPI schema for inbound Telegram Bot webhook update.
#[derive(Debug, Clone, Deserialize, Serialize, ToSchema)]
pub(crate) struct TelegramUpdateDto {
    /// Telegram update ID.
    #[serde(default)]
    pub(crate) update_id: i64,
    /// Optional message object.
    pub(crate) message: Option<TelegramMessageDto>,
}

/// JSON callback payload returned for authenticated Telegram commands.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub(crate) struct TelegramWebhookReplyDto {
    /// Indicates successful command processing.
    pub(crate) ok: bool,
    /// Executed command verb.
    pub(crate) command: String,
    /// Scrubbed callback text.
    pub(crate) reply_text: String,
}

impl From<TelegramUpdateDto> for TelegramUpdate {
    fn from(dto: TelegramUpdateDto) -> Self {
        Self {
            update_id: dto.update_id,
            message: dto.message.map(|m| TelegramMessage {
                chat: TelegramChat { id: m.chat.id },
                from: m.from.map(|u| TelegramUser { id: u.id }),
                text: m.text,
            }),
        }
    }
}

/// Compose canonical + alias Telegram webhook sub-router for `api-gateway`.
pub(crate) fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(receive_telegram_webhook))
        .routes(routes!(receive_telegram_webhook_alias))
}

async fn dispatch_telegram(
    state: AppState,
    headers: HeaderMap,
    payload: TelegramUpdateDto,
) -> Result<Response, ApiError> {
    let secret = headers
        .get("x-telegram-bot-api-secret-token")
        .and_then(|v| v.to_str().ok());
    let update: TelegramUpdate = payload.into();
    let outcome = state
        .telegram_handler
        .handle_update(secret, &update, Utc::now())
        .await?;

    match outcome {
        // Unauthorized probes return empty 200 OK so Telegram never retries or enumerates endpoints.
        TelegramWebhookOutcome::SilentDropUnauthorized | TelegramWebhookOutcome::Ignored => {
            Ok((StatusCode::OK, "").into_response())
        }
        TelegramWebhookOutcome::Reply { command, text } => Ok((
            StatusCode::OK,
            Json(TelegramWebhookReplyDto {
                ok: true,
                command,
                reply_text: text.as_str().to_string(),
            }),
        )
            .into_response()),
    }
}

#[utoipa::path(
    post,
    path = "/webhooks/v1/telegram",
    request_body = TelegramUpdateDto,
    responses(
        (status = 200, description = "Telegram update processed (empty body on silent unauthorized drop)", body = TelegramWebhookReplyDto)
    )
)]
async fn receive_telegram_webhook(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<TelegramUpdateDto>,
) -> Result<Response, ApiError> {
    dispatch_telegram(state, headers, payload).await
}

#[utoipa::path(
    post,
    path = "/api/v1/webhooks/telegram",
    request_body = TelegramUpdateDto,
    responses(
        (status = 200, description = "Backward-compatible Telegram webhook alias", body = TelegramWebhookReplyDto)
    )
)]
async fn receive_telegram_webhook_alias(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<TelegramUpdateDto>,
) -> Result<Response, ApiError> {
    dispatch_telegram(state, headers, payload).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{read_json, test_app};
    use axum::body::{Body, to_bytes};
    use axum::http::Request;
    use tower::ServiceExt as _;

    #[tokio::test]
    async fn telegram_routes_silent_drop_unauth_and_handle_status_on_both_paths() {
        let ctx = test_app();
        let secret = ctx.cfg.owner_api_key.expose().to_string();
        let body = serde_json::json!({
            "update_id": 1,
            "message": {
                "chat": { "id": 10001 },
                "from": { "id": 10001 },
                "text": "/status"
            }
        })
        .to_string();

        // Wrong secret returns silent empty 200 OK.
        let bad = ctx
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/webhooks/v1/telegram")
                    .header("x-telegram-bot-api-secret-token", "wrong")
                    .header("content-type", "application/json")
                    .body(Body::from(body.clone()))
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(bad.status(), StatusCode::OK);
        let raw = to_bytes(bad.into_body(), 4096).await.expect("bytes");
        assert!(raw.is_empty());

        // Valid secret works on both canonical and /api/v1 alias.
        for path in ["/webhooks/v1/telegram", "/api/v1/webhooks/telegram"] {
            let ok = ctx
                .app
                .clone()
                .oneshot(
                    Request::builder()
                        .method("POST")
                        .uri(path)
                        .header("x-telegram-bot-api-secret-token", &secret)
                        .header("content-type", "application/json")
                        .body(Body::from(body.clone()))
                        .expect("req"),
                )
                .await
                .expect("resp");
            assert_eq!(ok.status(), StatusCode::OK);
            let json = read_json(ok).await;
            assert_eq!(json["ok"], true);
            assert_eq!(json["command"], "/status");
        }
    }
}
