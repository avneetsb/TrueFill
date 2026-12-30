//! Official RFC 6238 Appendix B SHA-1 TOTP test vectors (`t = 59, 1_111_111_109,
//! 1_111_111_111, 1_234_567_890, 2_000_000_000`) plus `< 3 s` boundary sleep trigger verification
//! at `utc_sec = 28` and `59` (`tf-p1-f4-t5`).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use app_core::SecretString;
use async_trait::async_trait;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tf_brokers::auth::totp::{
    DEFAULT_TOTP_MIN_REMAINING_SEC, TotpClock, TotpError, boundary_sleep_needed,
    generate_totp_at_raw, generate_totp_with_boundary_guard,
};

#[test]
fn rfc6238_appendix_b_sha1_vectors_exact() {
    // Official RFC 6238 Appendix B 20-byte ASCII test seed ("12345678901234567890").
    let rfc_seed = b"12345678901234567890";

    // Official 8-digit SHA-1 vectors from RFC 6238 Table 1, plus their exact 6-digit mod-10^6 slices.
    let vectors: [(u64, &str, &str); 5] = [
        (59, "94287082", "287082"),
        (1_111_111_109, "07081804", "081804"),
        (1_111_111_111, "14050471", "050471"),
        (1_234_567_890, "89005924", "005924"),
        (2_000_000_000, "69279037", "279037"),
    ];

    for (idx, (ts, expected_8, expected_6)) in vectors.iter().enumerate() {
        let got_8 = generate_totp_at_raw(rfc_seed, *ts, 8).expect("8-digit totp");
        let got_6 = generate_totp_at_raw(rfc_seed, *ts, 6).expect("6-digit totp");
        assert_eq!(
            got_8.expose(),
            *expected_8,
            "RFC 6238 8-digit mismatch at vector {idx}"
        );
        assert_eq!(
            got_6.expose(),
            *expected_6,
            "RFC 6238 6-digit mismatch at vector {idx}"
        );
    }
}

struct SteppingClock {
    now_secs: AtomicU64,
    slept_secs: AtomicU64,
}

#[async_trait]
impl TotpClock for SteppingClock {
    fn now_utc_secs(&self) -> Result<u64, TotpError> {
        Ok(self.now_secs.load(Ordering::SeqCst))
    }

    async fn sleep(&self, duration: Duration) {
        let secs = duration.as_secs();
        self.slept_secs.fetch_add(secs, Ordering::SeqCst);
        self.now_secs.fetch_add(secs, Ordering::SeqCst);
    }
}

#[tokio::test]
async fn totp_boundary_guard_sleeps_at_28_and_59_and_skips_mid_window() {
    // Base32 encoding of RFC 6238 seed "12345678901234567890".
    let base32_rfc_seed = SecretString::new("GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ");

    // 1. utc_sec = 28 -> rem = 2 < 3 -> sleeps rem + 1 = 3 s (lands at utc_sec = 31).
    assert_eq!(
        boundary_sleep_needed(28, DEFAULT_TOTP_MIN_REMAINING_SEC),
        Some(Duration::from_secs(3))
    );
    let clock_28 = SteppingClock {
        now_secs: AtomicU64::new(28),
        slept_secs: AtomicU64::new(0),
    };
    let (otp_28, slept_28) = generate_totp_with_boundary_guard(
        &base32_rfc_seed,
        &clock_28,
        DEFAULT_TOTP_MIN_REMAINING_SEC,
    )
    .await
    .expect("totp at 28");
    assert!(slept_28);
    assert_eq!(clock_28.slept_secs.load(Ordering::SeqCst), 3);
    assert_eq!(clock_28.now_secs.load(Ordering::SeqCst), 31);
    assert_eq!(otp_28.expose(), "287082"); // step 1 matches t=59!

    // 2. utc_sec = 59 -> rem = 1 < 3 -> sleeps rem + 1 = 2 s (lands at utc_sec = 61).
    assert_eq!(
        boundary_sleep_needed(59, DEFAULT_TOTP_MIN_REMAINING_SEC),
        Some(Duration::from_secs(2))
    );
    let clock_59 = SteppingClock {
        now_secs: AtomicU64::new(59),
        slept_secs: AtomicU64::new(0),
    };
    let (_otp_59, slept_59) = generate_totp_with_boundary_guard(
        &base32_rfc_seed,
        &clock_59,
        DEFAULT_TOTP_MIN_REMAINING_SEC,
    )
    .await
    .expect("totp at 59");
    assert!(slept_59);
    assert_eq!(clock_59.slept_secs.load(Ordering::SeqCst), 2);
    assert_eq!(clock_59.now_secs.load(Ordering::SeqCst), 61);

    // 3. utc_sec = 45 -> rem = 15 >= 3 -> no sleep.
    assert_eq!(
        boundary_sleep_needed(45, DEFAULT_TOTP_MIN_REMAINING_SEC),
        None
    );
    let clock_45 = SteppingClock {
        now_secs: AtomicU64::new(45),
        slept_secs: AtomicU64::new(0),
    };
    let (otp_45, slept_45) = generate_totp_with_boundary_guard(
        &base32_rfc_seed,
        &clock_45,
        DEFAULT_TOTP_MIN_REMAINING_SEC,
    )
    .await
    .expect("totp at 45");
    assert!(!slept_45);
    assert_eq!(clock_45.slept_secs.load(Ordering::SeqCst), 0);
    assert_eq!(otp_45.expose(), "287082");
}
