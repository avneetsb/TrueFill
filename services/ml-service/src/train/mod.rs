//! C05 training modules inside `ml-service`.

/// `candle-nn 0.11.1` Metal/CPU CQL Offline RL trainer (`tf-p4-f2-t1`).
pub mod cql_offline_rl;
/// `forust-ml 0.8.1` Meta-Label GBDT (`LogLoss` & `SquaredLoss`) trainer (`tf-p4-f1-t2`).
pub mod meta_gbdt;
/// `forust-ml 0.8.1` Quantile MAE/MFE (`QuantileLoss`) stop-distance trainer (`tf-p4-f1-t2`).
pub mod quantile_mae_mfe;

#[cfg(test)]
mod forust_meta_gbdt {
    use super::meta_gbdt::{MetaGbdtConfig, train_meta_gbdt};
    use super::quantile_mae_mfe::train_quantile_mae_mfe;
    use crate::validate_ml_service_db_pool_cap;
    use app_config::AppConfig;
    use tf_ml::STATE_DIM;
    use tf_ml::triple_barrier::{
        REQUIRED_DATASET_ORIGIN, TripleBarrierDataset, TripleBarrierManifest, TripleBarrierRow,
    };

    fn make_dataset(origin: &str) -> TripleBarrierDataset {
        let mut rows = Vec::with_capacity(64);
        for i in 0..64_usize {
            let mut features = vec![0.0_f32; STATE_DIM];
            let signal = if i % 2 == 0 { 0.8_f32 } else { -0.8_f32 };
            features[0] = signal;
            features[1] = (i as f32) / 64.0;
            rows.push(TripleBarrierRow {
                entry_ts_ns: (i as i64) * 60_000_000_000,
                exit_ts_ns: ((i as i64) + 2) * 60_000_000_000,
                features,
                meta_label: if signal > 0.0 { 1.0 } else { 0.0 },
                realized_net_bps: if signal > 0.0 { 45.0 } else { -20.0 },
                mae_bps: if signal > 0.0 { 12.0 } else { 38.0 },
                mfe_bps: if signal > 0.0 { 70.0 } else { 15.0 },
            });
        }
        TripleBarrierDataset {
            manifest: TripleBarrierManifest {
                dataset_origin: origin.to_string(),
                dataset_snapshot_hash: [0x11_u8; 32],
                feature_schema_hash: [0x22_u8; 32],
                row_count: rows.len(),
            },
            rows,
        }
    }

    #[test]
    fn pre_c05_01_rejects_bad_origin_trains_and_enforces_pool_cap() {
        let mut cfg = AppConfig::for_tests();
        cfg.db_pool_max_connections = 6;
        assert!(validate_ml_service_db_pool_cap(&cfg).is_ok());
        cfg.db_pool_max_connections = 12;
        assert!(validate_ml_service_db_pool_cap(&cfg).is_err());

        // PRE-C05-01 rejects non-C09_RECORD_L5 dataset origin
        let bad_ds = make_dataset("SYNTH_OHLCV_ONLY");
        assert!(train_meta_gbdt(&bad_ds, &MetaGbdtConfig::default()).is_err());

        // Valid C09_RECORD_L5 trains deterministic LogLoss + SquaredLoss + save/load round-trip
        let good_ds = make_dataset(REQUIRED_DATASET_ORIGIN);
        let trained = train_meta_gbdt(&good_ds, &MetaGbdtConfig::default());
        assert!(trained.is_ok(), "meta GBDT fit failed: {trained:?}");
        if let Ok(art) = trained {
            assert_eq!(art.manifest.tree_count, 20);
            let mut pos_row = [0.0_f32; STATE_DIM];
            pos_row[0] = 0.8;
            let mut neg_row = [0.0_f32; STATE_DIM];
            neg_row[0] = -0.8;
            assert!(
                art.compiled.predict_proba(&pos_row) > art.compiled.predict_proba(&neg_row),
                "expected trained GBDT to rank positive signal above negative signal"
            );
        }

        // Quantile MAE/MFE q75 & q90 trainers fit cleanly
        let q_res = train_quantile_mae_mfe(&good_ds, 16);
        assert!(q_res.is_ok(), "quantile MAE/MFE fit failed: {q_res:?}");
    }
}
