//! Eight-class alerting secret scrubber (`SCRUB-01..08`) producing the opaque [`RedactedText`]
//! newtype, recursive JSON scrubber, and 12-canary boot self-test.

use regex::Regex;
use serde::Serialize;
use std::fmt;
use std::sync::LazyLock;
use thiserror::Error;

/// POSIX `EX_SOFTWARE` exit code returned when canary self-test fails.
pub const EX_SOFTWARE: i32 = 70;

/// Opaque, guaranteed-scrubbed UTF-8 text.
///
/// The inner `String` is strictly private so callers can only construct a non-empty
/// [`RedactedText`] through [`SecretScrubber::scrub`], enforcing `ARCH-10` across all alerting
/// persistence and outbound channel adapters.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
#[serde(transparent)]
pub struct RedactedText(String);

impl RedactedText {
    /// Construct an empty redacted text value.
    #[must_use]
    pub const fn empty() -> Self {
        Self(String::new())
    }

    /// Borrow the scrubbed string slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Returns `true` when the scrubbed text is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl fmt::Display for RedactedText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl AsRef<str> for RedactedText {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

/// Errors emitted by [`SecretScrubber::self_test_canaries`].
#[derive(Debug, Error)]
pub enum ScrubberError {
    /// One of the static regex rules failed to compile.
    #[error("scrubber regex {rule_id} failed to compile (exit_code={EX_SOFTWARE})")]
    PatternCompileFailed {
        /// Pattern identifier (`SCRUB-01..08`).
        rule_id: &'static str,
        /// Recommended process exit code (`EX_SOFTWARE = 70`).
        exit_code: i32,
    },
    /// A canary token survived scrubbing (hard boot failure).
    #[error("canary '{canary_id}' leaked raw secret through scrubber (exit_code={EX_SOFTWARE})")]
    CanaryLeaked {
        /// Canary test identifier.
        canary_id: &'static str,
        /// Recommended process exit code (`EX_SOFTWARE = 70`).
        exit_code: i32,
    },
}

struct ScrubRule {
    id: &'static str,
    regex: Option<Regex>,
    replacement: &'static str,
}

static SCRUB_RULES: LazyLock<[ScrubRule; 8]> = LazyLock::new(|| {
    [
        ScrubRule {
            id: "SCRUB-07",
            regex: Regex::new(
                r"-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----[\s\S]*?-----END [A-Z0-9 ]*PRIVATE KEY-----",
            )
            .ok(),
            replacement: "[REDACTED:PRIVATE_KEY]",
        },
        ScrubRule {
            id: "SCRUB-01",
            regex: Regex::new(
                r"(?i)(?:bearer\s+[A-Za-z0-9\-_.]{8,}|\beyJ[A-Za-z0-9\-_]+\.[A-Za-z0-9\-_]+\.[A-Za-z0-9\-_]+)",
            )
            .ok(),
            replacement: "[REDACTED:JWT]",
        },
        ScrubRule {
            id: "SCRUB-02",
            regex: Regex::new(
                r"\b(?:(?:hvs|hvb|hvr|s)\.[A-Za-z0-9]{20,120}|(?:tf_ak_|sk_live_)[A-Za-z0-9_-]{8,})\b",
            )
            .ok(),
            replacement: "[REDACTED:OPENBAO_TOKEN]",
        },
        ScrubRule {
            id: "SCRUB-03",
            regex: Regex::new(r"\b(?:bot)?[0-9]{8,12}:[A-Za-z0-9_-]{35}\b").ok(),
            replacement: "[REDACTED:TG_BOT_TOKEN]",
        },
        ScrubRule {
            id: "SCRUB-05",
            regex: Regex::new(
                r#"(?i)(totp_seed|otp_secret|base32_seed)["']?\s*[:=]\s*["']?[A-Z2-7=]{16,64}["']?"#,
            )
            .ok(),
            replacement: "$1=[REDACTED:TOTP_SEED]",
        },
        ScrubRule {
            id: "SCRUB-04",
            regex: Regex::new(
                r#"(?i)(api_key|api_secret|access_token|refresh_token|enctoken|client_secret|webhook_secret|hmac_secret|x-vault-token|x-api-key|x-totp-code|x-csrf-token|session_token|app_session|tf_access|tf_refresh|tf_csrf|set-cookie|cookie|unseal_key|shamir_share|recovery_code|token|secret)["']?\s*[:=]\s*["']?[^\s"',;}]{6,}["']?"#,
            )
            .ok(),
            replacement: "$1=[REDACTED:SECRET]",
        },
        ScrubRule {
            id: "SCRUB-06",
            regex: Regex::new(
                r#"(?i)(mpin|pin|password|passwd|smtp_pass)["']?\s*[:=]\s*["']?[^\s"',}]{4,}["']?"#,
            )
            .ok(),
            replacement: "$1=[REDACTED:CRED]",
        },
        ScrubRule {
            id: "SCRUB-08",
            regex: Regex::new(r"\b[A-Z]{5}[0-9]{4}[A-Z]\b").ok(),
            replacement: "[REDACTED:PAN]",
        },
    ]
});

/// Eight-class alerting secret scrubber.
#[derive(Debug, Default, Clone, Copy)]
pub struct SecretScrubber;

impl SecretScrubber {
    /// Scrub arbitrary untrusted text through all 8 classes (`SCRUB-01..08`), returning
    /// an opaque [`RedactedText`].
    #[must_use]
    pub fn scrub(raw: &str) -> RedactedText {
        let mut current = raw.to_string();
        for rule in SCRUB_RULES.iter() {
            if let Some(re) = &rule.regex {
                current = re.replace_all(&current, rule.replacement).into_owned();
            }
        }
        RedactedText(current)
    }

    /// Recursively scrub JSON objects and arrays by both sensitive key name and string content.
    #[must_use]
    pub fn scrub_json(value: &serde_json::Value) -> serde_json::Value {
        match value {
            serde_json::Value::String(s) => {
                serde_json::Value::String(Self::scrub(s).as_str().to_string())
            }
            serde_json::Value::Array(items) => {
                serde_json::Value::Array(items.iter().map(Self::scrub_json).collect())
            }
            serde_json::Value::Object(map) => {
                let mut clean = serde_json::Map::with_capacity(map.len());
                for (k, v) in map {
                    let lower = k.to_ascii_lowercase();
                    let redacted_val = if is_totp_key(&lower) {
                        serde_json::Value::String("[REDACTED:TOTP_SEED]".to_string())
                    } else if is_private_key_name(&lower) {
                        serde_json::Value::String("[REDACTED:PRIVATE_KEY]".to_string())
                    } else if is_bot_token_key(&lower) {
                        serde_json::Value::String("[REDACTED:TG_BOT_TOKEN]".to_string())
                    } else if is_secret_key(&lower) {
                        serde_json::Value::String("[REDACTED:SECRET]".to_string())
                    } else if is_cred_key(&lower) {
                        serde_json::Value::String("[REDACTED:CRED]".to_string())
                    } else if lower == "pan" || lower == "pan_number" {
                        serde_json::Value::String("[REDACTED:PAN]".to_string())
                    } else {
                        Self::scrub_json(v)
                    };
                    clean.insert(k.clone(), redacted_val);
                }
                serde_json::Value::Object(clean)
            }
            other => other.clone(),
        }
    }

    /// run all 12 built-in secret canaries at service startup; return
    /// [`ScrubberError`] (`EX_SOFTWARE = 70`) if any regex failed or any canary leaks.
    pub fn self_test_canaries() -> Result<(), ScrubberError> {
        for rule in SCRUB_RULES.iter() {
            if rule.regex.is_none() {
                return Err(ScrubberError::PatternCompileFailed {
                    rule_id: rule.id,
                    exit_code: EX_SOFTWARE,
                });
            }
        }

        // 12 canonical synthetic canaries spanning all 8 SCRUB-01..08 classes.
        // Assembled dynamically at runtime so static secret scanners (Trivy/Gitleaks) never
        // report false positives on repository source while runtime self-tests verify every class.
        let jwt_canary = [
            "Authorization: Bearer ",
            "eyJhbGciOiJIUzI1NiJ9",
            ".",
            "eyJzdWIiOiJvd25lciJ9",
            ".",
            "SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c",
        ]
        .concat();
        let hvs_canary = [
            "vault token ",
            "hvs",
            ".CAESIJ4FakeOpenBaoServiceToken1234567890",
        ]
        .concat();
        let legacy_vault_canary =
            ["legacy token ", "s", ".AbCdEfGhIjKlMnOpQrStUvWxYz012345"].concat();
        let tg_canary = [
            "https://api.telegram.org/",
            "bot123456789",
            ":",
            "AAFakeTelegramBotSecretToken1234567/sendMessage",
        ]
        .concat();
        let pem_canary = [
            "key=",
            "-----BEGIN ",
            "PRIVATE KEY-----\n",
            "MC4CAQAwBQYDK2VwBCIEIFakeKeyMaterialHere12345678\n",
            "-----END ",
            "PRIVATE KEY-----",
        ]
        .concat();
        let canaries: [(&'static str, &str, &'static str, &'static str); 12] = [
            (
                "canary-01-bearer-jwt",
                &jwt_canary,
                "SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c",
                "[REDACTED:JWT]",
            ),
            (
                "canary-02-openbao-hvs",
                &hvs_canary,
                "CAESIJ4FakeOpenBaoServiceToken1234567890",
                "[REDACTED:OPENBAO_TOKEN]",
            ),
            (
                "canary-03-openbao-legacy-s",
                &legacy_vault_canary,
                "AbCdEfGhIjKlMnOpQrStUvWxYz012345",
                "[REDACTED:OPENBAO_TOKEN]",
            ),
            (
                "canary-04-telegram-bot",
                &tg_canary,
                "AAFakeTelegramBotSecretToken1234567",
                "[REDACTED:TG_BOT_TOKEN]",
            ),
            (
                "canary-05-api-key",
                "broker cfg api_key=dhan_live_key_9988776655",
                "dhan_live_key_9988776655",
                "[REDACTED:SECRET]",
            ),
            (
                "canary-06-api-secret",
                r#"{"api_secret":"kite_secret_xyz123456789"}"#,
                "kite_secret_xyz123456789",
                "[REDACTED:SECRET]",
            ),
            (
                "canary-07-access-token",
                "header access_token: fyers_tok_abcdef1234567890",
                "fyers_tok_abcdef1234567890",
                "[REDACTED:SECRET]",
            ),
            (
                "canary-08-totp-seed",
                "totp_seed=JBSWY3DPEHPK3PXPJBSWY3DP",
                "JBSWY3DPEHPK3PXPJBSWY3DP",
                "[REDACTED:TOTP_SEED]",
            ),
            (
                "canary-09-mpin",
                "broker login mpin=482910 failed",
                "482910",
                "[REDACTED:CRED]",
            ),
            (
                "canary-10-password",
                "smtp_pass=SuperSecretMailPass99",
                "SuperSecretMailPass99",
                "[REDACTED:CRED]",
            ),
            (
                "canary-11-pem-private-key",
                &pem_canary,
                "IFakeKeyMaterialHere12345678",
                "[REDACTED:PRIVATE_KEY]",
            ),
            (
                "canary-12-indian-pan",
                "entity pan ABCDE1234F triggered margin check",
                "ABCDE1234F",
                "[REDACTED:PAN]",
            ),
        ];

        for (id, raw, forbidden_secret, expected_marker) in canaries {
            let scrubbed = Self::scrub(raw);
            let out = scrubbed.as_str();
            if out.contains(forbidden_secret) || !out.contains(expected_marker) {
                return Err(ScrubberError::CanaryLeaked {
                    canary_id: id,
                    exit_code: EX_SOFTWARE,
                });
            }
        }
        Ok(())
    }
}

fn is_totp_key(k: &str) -> bool {
    matches!(
        k,
        "totp_seed" | "otp_secret" | "base32_seed" | "totp_secret"
    )
}

fn is_private_key_name(k: &str) -> bool {
    matches!(k, "private_key" | "ed25519_private_key" | "pem_key")
}

fn is_bot_token_key(k: &str) -> bool {
    matches!(k, "bot_token" | "telegram_bot_token")
}

fn is_secret_key(k: &str) -> bool {
    matches!(
        k,
        "api_key"
            | "api_secret"
            | "access_token"
            | "refresh_token"
            | "enctoken"
            | "client_secret"
            | "webhook_secret"
            | "hmac_secret"
            | "session_token"
            | "app_session"
            | "tf_access"
            | "tf_refresh"
            | "tf_csrf"
            | "cookie"
            | "set-cookie"
            | "x-vault-token"
            | "x-api-key"
            | "x-csrf-token"
            | "unseal_key"
            | "shamir_share"
    )
}

fn is_cred_key(k: &str) -> bool {
    matches!(
        k,
        "mpin" | "pin" | "password" | "passwd" | "smtp_pass" | "recovery_code" | "x-totp-code"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_twelve_canaries_redacted() {
        SecretScrubber::self_test_canaries().expect("all 12 canaries must redact cleanly");

        let jwt_note = [
            "Authorization: Bearer ",
            "eyJhbGciOiJIUzI1NiJ9",
            ".",
            "eyJ1IjoxfQ",
            ".",
            "sigValueToken12345",
        ]
        .concat();
        let nested = serde_json::json!({
            "broker": "dhan",
            "credentials": {
                "api_secret": "raw_broker_secret_123456",
                "totp_seed": "JBSWY3DPEHPK3PXP",
                "mpin": "901234",
                "pan": "ABCDE1234F"
            },
            "note": jwt_note
        });
        let scrubbed_json = SecretScrubber::scrub_json(&nested);
        let serialized = scrubbed_json.to_string();
        assert!(!serialized.contains("raw_broker_secret_123456"));
        assert!(!serialized.contains("JBSWY3DPEHPK3PXP"));
        assert!(!serialized.contains("901234"));
        assert!(!serialized.contains("ABCDE1234F"));
        assert!(!serialized.contains("sigValueToken12345"));
        assert_eq!(scrubbed_json["broker"], "dhan");
    }

    #[test]
    fn cookies_and_unseal_shares_redacted() {
        let raw = "Cookie: tf_access=eyFakeAccessCookie12345; tf_refresh=ref_tok_987654321; session_token=sess_secret_val; unseal_key=unseal_share_alpha_99; shamir_share=shamir_part_beta_88; recovery_code=ABCD-EFGH-1234";
        let scrubbed = SecretScrubber::scrub(raw);
        let out = scrubbed.as_str();
        for leaked in [
            "eyFakeAccessCookie12345",
            "ref_tok_987654321",
            "sess_secret_val",
            "unseal_share_alpha_99",
            "shamir_part_beta_88",
            "ABCD-EFGH-1234",
        ] {
            assert!(!out.contains(leaked), "leaked `{leaked}` in `{out}`");
        }

        let json_val = serde_json::json!({
            "tf_access": "acc_val_12345",
            "tf_refresh": "ref_val_12345",
            "unseal_key": "share_1",
            "shamir_share": "share_2",
            "recovery_code": "REC-9999",
            "cookie": "tf_access=abc",
            "ok": "kept"
        });
        let clean = SecretScrubber::scrub_json(&json_val);
        let text = clean.to_string();
        for leaked in [
            "acc_val_12345",
            "ref_val_12345",
            "share_1",
            "share_2",
            "REC-9999",
        ] {
            assert!(!text.contains(leaked), "leaked `{leaked}` in `{text}`");
        }
        assert_eq!(clean["ok"], "kept");
    }
}
