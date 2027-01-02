//! Write-only broker credential onboarding & partial rotation delegating 100% to vault
//! [`app_secrets::admin_client::OpenBaoAdminClient`] (`tf-p5-f3-t04`).

use std::collections::BTreeMap;

use app_core::{AppError, AppResult, SecretString};
use app_secrets::admin_client::{OpenBaoAdminClient, StorageMode};
use chrono::Utc;
use totp_rs::{Algorithm as TotpAlgo, Builder as TotpBuilder, Secret as TotpSecret};
use uuid::Uuid;

use crate::hub::audit::BrokerAuditLog;
use crate::hub::catalog::{find_descriptor, static_vault_rel_path, validate_and_mask_fields};
use crate::hub::types::{BrokerExecutionMode, TotpPreviewDto};

/// Error code string returned when `LIVE_ARMED` is blocked on an ephemeral dev Vault (`HTTP 412`).
pub const ERR_VAULT_DEV_MEMORY_ONLY: &str = "VAULT_DEV_MEMORY_ONLY";

/// Outcome of saving or partially rotating broker credentials via OpenBao.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CredentialSaveOutcome {
    /// New OpenBao KV v2 version written.
    pub vault_kv_version: u32,
    /// Non-secret `••••last4` previews for newly written fields.
    pub updated_masks: BTreeMap<String, String>,
    /// OpenBao KV path written (`truefill/brokers/{slug}`).
    pub openbao_path: String,
}

/// Write-only broker onboarding service built strictly over Vault [`OpenBaoAdminClient`].
#[derive(Clone)]
pub struct BrokerVaultOnboarding {
    openbao: OpenBaoAdminClient,
    audit: BrokerAuditLog,
}

impl BrokerVaultOnboarding {
    /// Construct a new onboarding service sharing Vault's [`OpenBaoAdminClient`].
    #[must_use]
    pub fn new(openbao: OpenBaoAdminClient, audit: BrokerAuditLog) -> Self {
        Self { openbao, audit }
    }

    /// Borrow the underlying Vault [`OpenBaoAdminClient`].
    #[must_use]
    pub const fn openbao(&self) -> &OpenBaoAdminClient {
        &self.openbao
    }

    /// Save initial credentials or partially rotate changed fields via OpenBao KV v2 `PATCH`
    /// without ever reading back existing secrets.
    #[allow(clippy::too_many_arguments)]
    pub async fn save_or_rotate_credentials(
        &self,
        account_id: Uuid,
        provider_slug: &str,
        fields: &BTreeMap<String, SecretString>,
        is_rotation: bool,
        cas_version: Option<u32>,
        actor_session_id: Option<Uuid>,
    ) -> AppResult<CredentialSaveOutcome> {
        let desc = find_descriptor(provider_slug).ok_or_else(|| {
            AppError::Validation(format!("unsupported broker slug '{provider_slug}'"))
        })?;
        let (cleaned, updated_masks) = validate_and_mask_fields(&desc, fields, is_rotation)?;
        let openbao_path = static_vault_rel_path(&desc.slug).ok_or_else(|| {
            AppError::Validation(format!("unsupported broker slug '{provider_slug}'"))
        })?;

        let new_ver = self
            .openbao
            .kv2_write_or_patch(openbao_path, cleaned, cas_version)
            .await?;

        self.audit.record(
            Some(account_id),
            if is_rotation {
                "CREDENTIALS_ROTATED"
            } else {
                "CREDENTIALS_ONBOARDED"
            },
            actor_session_id,
            "OK",
            format!(
                "provider={} kv_version={} fields={}",
                desc.slug,
                new_ver,
                updated_masks.keys().cloned().collect::<Vec<_>>().join(",")
            ),
        );

        Ok(CredentialSaveOutcome {
            vault_kv_version: new_ver,
            updated_masks,
            openbao_path: openbao_path.to_string(),
        })
    }

    /// Guard promotion to [`BrokerExecutionMode::LiveArmed`] against `LocalDevMemoryOnly` Vault
    /// (`HTTP 412 VAULT_DEV_MEMORY_ONLY`) or sealed Vault.
    pub async fn guard_execution_mode_transition(
        &self,
        account_id: Uuid,
        provider_slug: &str,
        requested_mode: BrokerExecutionMode,
        actor_session_id: Option<Uuid>,
    ) -> AppResult<StorageMode> {
        let health = self.openbao.health().await?;
        if requested_mode == BrokerExecutionMode::LiveArmed {
            if !health.reachable || health.sealed {
                self.audit.record(
                    Some(account_id),
                    "EXECUTION_MODE_BLOCKED",
                    actor_session_id,
                    "VAULT_SEALED",
                    format!("blocked LIVE_ARMED for {provider_slug}: vault sealed or unreachable"),
                );
                return Err(AppError::Unavailable(
                    "Secret Vault is sealed or unreachable; unlock Vault before arming live trading."
                        .to_string(),
                ));
            }
            if health.storage_mode == StorageMode::LocalDevMemoryOnly {
                self.audit.record(
                    Some(account_id),
                    "EXECUTION_MODE_BLOCKED",
                    actor_session_id,
                    ERR_VAULT_DEV_MEMORY_ONLY,
                    format!("blocked LIVE_ARMED for {provider_slug}: ephemeral dev-memory vault"),
                );
                return Err(AppError::Forbidden(format!(
                    "{ERR_VAULT_DEV_MEMORY_ONLY}: OpenBao is running in ephemeral dev-memory mode; persistent Raft storage is required for LIVE_ARMED."
                )));
            }
        }
        self.audit.record(
            Some(account_id),
            "EXECUTION_MODE_UPDATED",
            actor_session_id,
            "OK",
            format!("provider={provider_slug} mode={requested_mode:?}"),
        );
        Ok(health.storage_mode)
    }

    /// Statelessly validate a Base32 TOTP seed via `totp-rs 6.0.0`, compute the current 6-digit
    /// phone verification code + remaining seconds (`1..=30`), and drop/zeroize the seed
    /// immediately without ever persisting or logging it.
    pub fn preview_totp_code(seed_base32: SecretString) -> AppResult<TotpPreviewDto> {
        let normalized = seed_base32
            .expose()
            .trim()
            .replace([' ', '-'], "")
            .to_ascii_uppercase();
        drop(seed_base32);
        if normalized.len() < 16 {
            return Err(AppError::Validation(
                "Authenticator setup key must be at least 16 Base32 characters.".to_string(),
            ));
        }
        let secret = TotpSecret::try_from_base32(&normalized).map_err(|e| {
            AppError::Validation(format!("Invalid Base32 authenticator setup key: {e}"))
        })?;
        let totp = TotpBuilder::new()
            .with_algorithm(TotpAlgo::SHA1)
            .with_digits(6)
            .with_skew(1)
            .with_secret(secret)
            .build()
            .map_err(|e| AppError::Internal(format!("totp preview build failed: {e}")))?;

        let now = Utc::now().timestamp().max(0) as u64;
        let code = totp.generate(now).to_string();
        let remaining = (30 - (now % 30)) as u8;
        Ok(TotpPreviewDto {
            code,
            remaining_secs: remaining.clamp(1, 30),
        })
    }
}

/// Unit tests.
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
pub mod tests {
    use super::*;
    use app_config::AppConfig;
    use app_pools::HttpClientPool;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn make_onboarding(uri: String) -> (BrokerVaultOnboarding, BrokerAuditLog) {
        let pool = HttpClientPool::build(&AppConfig::for_tests()).unwrap();
        let openbao = OpenBaoAdminClient::new(
            pool,
            uri,
            SecretString::new("s.test-broker-writer"),
            "secret".to_string(),
        );
        let audit = BrokerAuditLog::default();
        (BrokerVaultOnboarding::new(openbao, audit.clone()), audit)
    }

    #[tokio::test]
    async fn full_onboarding_partial_rotation_dev_vault_block_and_stateless_totp_preview() {
        let server = MockServer::start().await;
        let (svc, audit) = make_onboarding(server.uri());
        let acct = Uuid::now_v7();

        // 1. Initial onboarding (PATCH 404 -> POST 200 v1)
        Mock::given(method("PATCH"))
            .and(path("/v1/secret/data/truefill/brokers/dhan"))
            .respond_with(ResponseTemplate::new(404))
            .up_to_n_times(1)
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/v1/secret/data/truefill/brokers/dhan"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!({ "data": { "version": 1 } })),
            )
            .up_to_n_times(1)
            .mount(&server)
            .await;

        let mut init = BTreeMap::new();
        init.insert("client_id".to_string(), SecretString::new("1100998877"));
        init.insert(
            "api_key".to_string(),
            SecretString::new("dhan_key_12345678"),
        );
        init.insert(
            "api_secret".to_string(),
            SecretString::new("dhan_secret_abcdef123456"),
        );
        let res1 = svc
            .save_or_rotate_credentials(acct, "dhan", &init, false, None, None)
            .await
            .unwrap();
        assert_eq!(res1.vault_kv_version, 1);
        assert_eq!(
            res1.updated_masks.get("api_secret").map(String::as_str),
            Some("••••3456")
        );

        // 2. Partial rotation (PATCH 200 v2 preserving untouched keys without readback)
        Mock::given(method("PATCH"))
            .and(path("/v1/secret/data/truefill/brokers/dhan"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!({ "data": { "version": 2 } })),
            )
            .mount(&server)
            .await;
        let mut rot = BTreeMap::new();
        rot.insert(
            "api_secret".to_string(),
            SecretString::new("dhan_secret_rotated_9999"),
        );
        let res2 = svc
            .save_or_rotate_credentials(acct, "dhan", &rot, true, Some(1), None)
            .await
            .unwrap();
        assert_eq!(res2.vault_kv_version, 2);
        assert_eq!(res2.updated_masks.len(), 1);

        // 3. LocalDevMemoryOnly blocks LIVE_ARMED promotion (412 semantic guard)
        Mock::given(method("GET"))
            .and(path("/v1/sys/health"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "initialized": true,
                "sealed": false,
                "storage_type": "inmem",
                "version": "2.7.4"
            })))
            .up_to_n_times(1)
            .mount(&server)
            .await;
        let err = svc
            .guard_execution_mode_transition(acct, "dhan", BrokerExecutionMode::LiveArmed, None)
            .await
            .unwrap_err();
        assert!(err.to_string().contains(ERR_VAULT_DEV_MEMORY_ONLY));

        // 4. PersistentRaft permits LIVE_ARMED
        Mock::given(method("GET"))
            .and(path("/v1/sys/health"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "initialized": true,
                "sealed": false,
                "storage_type": "raft",
                "version": "2.7.4"
            })))
            .mount(&server)
            .await;
        let mode = svc
            .guard_execution_mode_transition(acct, "dhan", BrokerExecutionMode::LiveArmed, None)
            .await
            .unwrap();
        assert_eq!(mode, StorageMode::PersistentRaft);

        // 5. Stateless TOTP preview returns valid 6-digit code and leaves zero audit seed
        let preview = BrokerVaultOnboarding::preview_totp_code(SecretString::new(
            "JBSWY3DPEHPK3PXPJBSWY3DPEHPK3PXP",
        ))
        .unwrap();
        assert_eq!(preview.code.len(), 6);
        assert!(preview.code.chars().all(|c| c.is_ascii_digit()));
        assert!((1..=30).contains(&preview.remaining_secs));
        assert!(
            audit
                .list_recent(20)
                .iter()
                .all(|e| !e.detail_redacted.contains("JBSWY3DPEHPK3PXP"))
        );
    }
}
