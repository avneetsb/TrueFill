#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `tf-p4-f5-t2`: Verify `RETIRED` postmortem sealing stamps `180`-day search registry zombie cooldown key
//! and search registry cooldown blocks re-evaluation immediately for 180 days.

use tf_core::Paise;
use tf_governance::decay::{REGISTRY_ZOMBIE_COOLDOWN_DAYS, seal_retirement_postmortem};
use uuid::Uuid;

#[test]
fn retirement_seals_postmortem_and_stamps_180d_registry_zombie_key() {
    let ast_hash = *blake3::hash(b"retired-strategy-ast-v1").as_bytes();
    let today_days = 20_818_i64; // 2026-12-30
    let rec = seal_retirement_postmortem(
        Uuid::from_bytes([0x10; 16]),
        Uuid::from_bytes([0x20; 16]),
        ast_hash,
        "ZERODHA-EQ-01",
        "ALPHA_DECAY",
        Paise(-125_000),
        84,
        today_days,
    );

    assert_eq!(
        rec.registry_cooldown_until_epoch_days,
        today_days + REGISTRY_ZOMBIE_COOLDOWN_DAYS
    );
    let expected_hex = blake3::Hash::from_bytes(ast_hash).to_hex();
    assert_eq!(
        rec.registry_zombie_cache_key,
        format!("tf:registry:zombie:{expected_hex}")
    );
    // Any day < cooldown_until_epoch_days is actively blocked as zombie (0 CPU evaluation)
    assert!(today_days + 179 < rec.registry_cooldown_until_epoch_days);
    assert!(today_days + 180 >= rec.registry_cooldown_until_epoch_days);
}
