//! Metadata-driven Indian broker catalog (`dhan`, `zerodha`, `fyers`) (`tf-p5-f3-t03`).

use std::collections::BTreeMap;

use app_core::{AppError, AppResult, SecretString};
use regex::Regex;

use crate::hub::types::{
    BrokerCatalogDto, BrokerDescriptor, FieldSpec, OAuthFlowKind, mask_preview,
};

/// Return the canonical metadata-driven catalog of supported Indian brokers.
#[must_use]
pub fn broker_catalog() -> BrokerCatalogDto {
    BrokerCatalogDto {
        providers: vec![
            BrokerDescriptor {
                slug: "dhan".to_string(),
                display_name: "Dhan".to_string(),
                role_badge: "F&O Primary".to_string(),
                segments: vec!["NSE".to_string(), "NFO".to_string(), "BSE".to_string()],
                portal_setup_url: "https://web.dhan.co/".to_string(),
                redirect_uri_template: "{origin}/api/v1/brokers/oauth/callback/dhan".to_string(),
                required_fields: vec![
                    FieldSpec {
                        key: "client_id".to_string(),
                        label: "Client ID".to_string(),
                        is_secret: false,
                        regex_hint: "^[A-Za-z0-9]{4,24}$".to_string(),
                        optional_on_rotate: true,
                    },
                    FieldSpec {
                        key: "api_key".to_string(),
                        label: "App Key".to_string(),
                        is_secret: true,
                        regex_hint: "^[A-Za-z0-9_\\-]{8,128}$".to_string(),
                        optional_on_rotate: true,
                    },
                    FieldSpec {
                        key: "api_secret".to_string(),
                        label: "App Secret".to_string(),
                        is_secret: true,
                        regex_hint: "^[A-Za-z0-9_\\-+/=]{12,256}$".to_string(),
                        optional_on_rotate: true,
                    },
                    FieldSpec {
                        key: "totp_seed".to_string(),
                        label: "Authenticator Setup Key (Optional)".to_string(),
                        is_secret: true,
                        regex_hint: "^[A-Z2-7=]{16,64}$".to_string(),
                        optional_on_rotate: true,
                    },
                ],
                oauth_flow_kind: OAuthFlowKind::AccessTokenOrOAuth,
                token_ttl_hours: 24,
                daily_cutoff_ist: "06:00 IST".to_string(),
                sebi_static_ip_required: true,
            },
            BrokerDescriptor {
                slug: "zerodha".to_string(),
                display_name: "Zerodha Kite".to_string(),
                role_badge: "EQ Primary".to_string(),
                segments: vec!["NSE".to_string(), "BSE".to_string(), "NFO".to_string()],
                portal_setup_url: "https://developers.kite.trade/".to_string(),
                redirect_uri_template: "{origin}/api/v1/brokers/oauth/callback/zerodha".to_string(),
                required_fields: vec![
                    FieldSpec {
                        key: "client_id".to_string(),
                        label: "Kite User ID".to_string(),
                        is_secret: false,
                        regex_hint: "^[A-Z0-9]{4,12}$".to_string(),
                        optional_on_rotate: true,
                    },
                    FieldSpec {
                        key: "api_key".to_string(),
                        label: "App Key".to_string(),
                        is_secret: true,
                        regex_hint: "^[A-Za-z0-9]{8,64}$".to_string(),
                        optional_on_rotate: true,
                    },
                    FieldSpec {
                        key: "api_secret".to_string(),
                        label: "App Secret".to_string(),
                        is_secret: true,
                        regex_hint: "^[A-Za-z0-9]{12,128}$".to_string(),
                        optional_on_rotate: true,
                    },
                    FieldSpec {
                        key: "totp_seed".to_string(),
                        label: "Authenticator Setup Key".to_string(),
                        is_secret: true,
                        regex_hint: "^[A-Z2-7=]{16,64}$".to_string(),
                        optional_on_rotate: true,
                    },
                ],
                oauth_flow_kind: OAuthFlowKind::AutoTotpWithManualFallback,
                token_ttl_hours: 24,
                daily_cutoff_ist: "06:00 IST".to_string(),
                sebi_static_ip_required: true,
            },
            BrokerDescriptor {
                slug: "fyers".to_string(),
                display_name: "Fyers".to_string(),
                role_badge: "Redundant Failover".to_string(),
                segments: vec![
                    "NSE".to_string(),
                    "NFO".to_string(),
                    "MCX".to_string(),
                    "BSE".to_string(),
                ],
                portal_setup_url: "https://myapi.fyers.in/dashboard/".to_string(),
                redirect_uri_template: "{origin}/api/v1/brokers/oauth/callback/fyers".to_string(),
                required_fields: vec![
                    FieldSpec {
                        key: "client_id".to_string(),
                        label: "Fyers Client ID".to_string(),
                        is_secret: false,
                        regex_hint: "^[A-Za-z0-9\\-]{5,32}$".to_string(),
                        optional_on_rotate: true,
                    },
                    FieldSpec {
                        key: "api_key".to_string(),
                        label: "App ID".to_string(),
                        is_secret: true,
                        regex_hint: "^[A-Za-z0-9\\-]{8,64}$".to_string(),
                        optional_on_rotate: true,
                    },
                    FieldSpec {
                        key: "api_secret".to_string(),
                        label: "Secret Key".to_string(),
                        is_secret: true,
                        regex_hint: "^[A-Za-z0-9_\\-]{8,128}$".to_string(),
                        optional_on_rotate: true,
                    },
                    FieldSpec {
                        key: "totp_seed".to_string(),
                        label: "Authenticator Setup Key".to_string(),
                        is_secret: true,
                        regex_hint: "^[A-Z2-7=]{16,64}$".to_string(),
                        optional_on_rotate: true,
                    },
                ],
                oauth_flow_kind: OAuthFlowKind::OAuthRedirect,
                token_ttl_hours: 24,
                daily_cutoff_ist: "06:00 IST".to_string(),
                sebi_static_ip_required: true,
            },
        ],
    }
}

/// Look up a [`BrokerDescriptor`] by provider slug (`dhan`, `zerodha`, `fyers`).
#[must_use]
pub fn find_descriptor(slug: &str) -> Option<BrokerDescriptor> {
    let norm = slug.trim().to_ascii_lowercase();
    broker_catalog()
        .providers
        .into_iter()
        .find(|d| d.slug == norm)
}

/// Map a broker provider slug to its compile-time static OpenBao KV v2 relative path.
#[must_use]
pub fn static_vault_rel_path(slug: &str) -> Option<&'static str> {
    match slug.trim().to_ascii_lowercase().as_str() {
        "dhan" => Some("truefill/brokers/dhan"),
        "zerodha" => Some("truefill/brokers/zerodha"),
        "fyers" => Some("truefill/brokers/fyers"),
        _ => None,
    }
}

/// Validate submitted credential fields against [`BrokerDescriptor`] regex rules and return
/// non-secret masked previews (`••••last4`) for non-empty fields.
///
/// When `is_rotation` is `false` (initial onboarding), all non-optional fields (`client_id`,
/// `api_key`, `api_secret`) must be supplied; during rotation, blank fields are skipped so
/// partial KV v2 `PATCH` preserves untouched keys without readback.
pub fn validate_and_mask_fields(
    descriptor: &BrokerDescriptor,
    submitted: &BTreeMap<String, SecretString>,
    is_rotation: bool,
) -> AppResult<(BTreeMap<String, SecretString>, BTreeMap<String, String>)> {
    let mut cleaned = BTreeMap::new();
    let mut masked = BTreeMap::new();

    for spec in &descriptor.required_fields {
        let maybe_val = submitted
            .get(&spec.key)
            .map(|s| s.expose().trim().to_string())
            .filter(|s| !s.is_empty());

        match maybe_val {
            Some(val) => {
                let re = Regex::new(&spec.regex_hint).map_err(|e| {
                    AppError::Internal(format!("invalid catalog regex for {}: {e}", spec.key))
                })?;
                if !re.is_match(&val) {
                    return Err(AppError::Validation(format!(
                        "Field '{}' failed format check for {}",
                        spec.label, descriptor.display_name
                    )));
                }
                masked.insert(spec.key.clone(), mask_preview(&val));
                cleaned.insert(spec.key.clone(), SecretString::new(val));
            }
            None => {
                let required_initially = !is_rotation && spec.key != "totp_seed";
                if required_initially {
                    return Err(AppError::Validation(format!(
                        "Field '{}' is required for initial {} onboarding",
                        spec.label, descriptor.display_name
                    )));
                }
            }
        }
    }

    if cleaned.is_empty() {
        return Err(AppError::Validation(
            "At least one credential field must be supplied".to_string(),
        ));
    }

    Ok((cleaned, masked))
}

/// Unit tests.
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
pub mod tests {
    use super::*;
    use crate::hub::types::{BrokerCardDto, BrokerExecutionMode};
    use uuid::Uuid;

    #[test]
    fn catalog_describes_all_three_indian_brokers_with_regex_and_zero_secret_dtos() {
        let cat = broker_catalog();
        assert_eq!(cat.providers.len(), 3);
        let slugs: Vec<&str> = cat.providers.iter().map(|p| p.slug.as_str()).collect();
        assert_eq!(slugs, vec!["dhan", "zerodha", "fyers"]);

        let dhan = find_descriptor("dhan").expect("dhan descriptor");
        let mut good = BTreeMap::new();
        good.insert("client_id".to_string(), SecretString::new("1100459912"));
        good.insert(
            "api_key".to_string(),
            SecretString::new("dhan_key_canary_8899"),
        );
        good.insert(
            "api_secret".to_string(),
            SecretString::new("dhan_secret_canary_7766"),
        );
        let (cleaned, masked) = validate_and_mask_fields(&dhan, &good, false).expect("valid");
        assert_eq!(cleaned.len(), 3);
        assert_eq!(masked.get("api_key").map(String::as_str), Some("••••8899"));
        assert_eq!(
            masked.get("api_secret").map(String::as_str),
            Some("••••7766")
        );

        // Partial rotation allows updating only api_secret while leaving others blank
        let mut rotate = BTreeMap::new();
        rotate.insert("api_key".to_string(), SecretString::new(""));
        rotate.insert(
            "api_secret".to_string(),
            SecretString::new("rotated_secret_value_1234"),
        );
        let (rot_clean, rot_mask) =
            validate_and_mask_fields(&dhan, &rotate, true).expect("partial rotate");
        assert_eq!(rot_clean.len(), 1);
        assert_eq!(
            rot_mask.get("api_secret").map(String::as_str),
            Some("••••1234")
        );

        // Bad regex rejected cleanly
        let mut bad = BTreeMap::new();
        bad.insert("client_id".to_string(), SecretString::new("x"));
        assert!(validate_and_mask_fields(&dhan, &bad, true).is_err());

        // Zero-secret serialization check on BrokerCardDto
        let card = BrokerCardDto {
            broker_account_id: Uuid::now_v7(),
            provider_slug: "dhan".to_string(),
            display_name: "Dhan".to_string(),
            role_badge: "F&O Primary".to_string(),
            execution_mode: BrokerExecutionMode::Paper,
            vault_kv_version: 2,
            credentials_masked: masked,
            client_id_masked: "••••9912".to_string(),
            auth_state: "CONNECTED".to_string(),
            token_issued_at: None,
            token_expires_at: None,
            last_probe_status: "PASS".to_string(),
            last_probe_at: None,
            static_ip_verified: true,
            available_cash_paise: 50_000_000,
            collateral_margin_paise: 25_000_000,
        };
        let serialized = serde_json::to_string(&card).expect("json");
        assert!(!serialized.contains("dhan_key_canary_8899"));
        assert!(!serialized.contains("dhan_secret_canary_7766"));
    }
}
