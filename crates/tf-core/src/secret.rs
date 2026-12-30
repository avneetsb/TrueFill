//! Redacted, zeroized `SecretString` re-export over `app_core::SecretString`.
//!
//! Zero duplicate wrapper struct is introduced; `Serialize` remains unimplemented
//! so credentials can never serialize into DTOs, logs, or NATS payloads.

pub use app_core::SecretString;
use subtle::ConstantTimeEq;

/// Extension methods adding TrueFill naming ergonomics over `app_core::SecretString`.
pub trait SecretStringExt {
    /// Explicitly borrow the underlying plaintext secret value.
    fn expose_secret(&self) -> &str;

    /// Compare two secrets in constant time using `subtle::ConstantTimeEq`.
    fn ct_eq(&self, other: &Self) -> bool;
}

impl SecretStringExt for SecretString {
    #[inline]
    fn expose_secret(&self) -> &str {
        self.expose()
    }

    #[inline]
    fn ct_eq(&self, other: &Self) -> bool {
        self.expose()
            .as_bytes()
            .ct_eq(other.expose().as_bytes())
            .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secret_redacts_debug_display_and_compares_constant_time() {
        let a = SecretString::new("TEST_ONLY_secret_token_alpha");
        let b = SecretString::new("TEST_ONLY_secret_token_alpha");
        let c = SecretString::new("TEST_ONLY_secret_token_omega");

        let dbg = format!("{a:?}");
        let disp = format!("{a}");
        assert!(dbg.contains("[REDACTED]"));
        assert!(!dbg.contains("TEST_ONLY_"));
        assert_eq!(disp, "[REDACTED]");
        assert_eq!(a.expose_secret(), "TEST_ONLY_secret_token_alpha");
        assert!(a.ct_eq(&b));
        assert!(!a.ct_eq(&c));
    }
}
