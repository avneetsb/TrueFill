//! Criterion benchmark verifying `< 200 ns` zero-alloc Approval Gates `CertCache::authorize()` (`tf-p2-f6-t3`).

use std::collections::BTreeMap;
use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use ed25519_dalek::{Signer, SigningKey};
use tf_core::{BrokerId, OrderIntent, Paise};
use tf_governance::cert::{
    ArtifactHashes, CERT_SCHEMA_VERSION_V1, PromotionCert, hash_broker_account_id, hash_utf8_field,
};
use tf_governance::cert_cache::CertCache;
use tf_governance::lifecycle::DeploymentStage;
use uuid::Uuid;

fn bench_governance_cert_cache_hit(c: &mut Criterion) {
    let seed: [u8; 32] = core::array::from_fn(|i| ((i as u8).wrapping_mul(31)).wrapping_add(11));
    let sk = SigningKey::from_bytes(&seed);
    let mut keys = BTreeMap::new();
    keys.insert(1_u32, sk.verifying_key());
    let mut cache = CertCache::new(keys);

    let strat = Uuid::from_u128(0x0194_0001_0002_7003_8004_0005_0006_0007);
    let acct_hash = hash_broker_account_id("dhan-live-01");
    let artifacts = ArtifactHashes {
        strategy_ir_hash: [0x11; 32],
        ml_model_hash: [0x22; 32],
        position_mgmt_hash: [0x33; 32],
        kernel_version_hash: [0x44; 32],
    };
    let issued = 1_798_600_000_000_000_000_i64;
    let expires = issued + 86_400_000_000_000;
    let cert = PromotionCert {
        schema_version: CERT_SCHEMA_VERSION_V1,
        cert_id: Uuid::from_u128(0x0194_9999_0000_7000_8000_0000_0000_0001),
        strategy_id: strat,
        broker_id: BrokerId::Dhan,
        broker_account_hash: acct_hash,
        stage: DeploymentStage::FullLive,
        artifacts,
        capital_cap_paise: Paise(100_000_000),
        max_lots: 20,
        issued_at_ns: issued,
        expires_at_ns: expires,
        approved_by_hash: hash_utf8_field(b"actor:", "owner"),
        key_version: 1,
    };
    let raw = cert.canonical_signing_bytes();
    let sig = sk.sign(&raw).to_bytes();
    let _ = cache.load_verified(&raw, &sig);

    c.bench_function("governance_cert_cache_hit/authorize_zero_alloc", |b| {
        b.iter(|| {
            black_box(cache.authorize(
                black_box(strat),
                black_box(&acct_hash),
                black_box(&artifacts),
                black_box(OrderIntent::Opening),
                black_box(Paise(50_000_000)),
                black_box(4),
                black_box(issued + 1_000),
            ))
        });
    });
}

criterion_group!(benches, bench_governance_cert_cache_hit);
criterion_main!(benches);
