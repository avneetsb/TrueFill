#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `tf-p4-f7-t3`: FY lock blocking on unresolved diffs (`ERR_TAX_UNRESOLVED_DIFFS`) and
//! SHA-256 + Ed25519 signed 8-file CA ZIP exporter (`truefill_tax_{pan_masked}_{fy}_v{ver}.zip`).

use std::io::Cursor;

use chrono::NaiveDate;
use ed25519_dalek::SigningKey;
use tf_tax::advance_tax::{AdvanceTaxInput, estimate_advance_tax_and_interest};
use tf_tax::business::compute_business_income;
use tf_tax::export::{
    CA_PACK_FILENAMES, CaExportPackInput, TaxExportError, build_signed_ca_zip_pack,
};
use tf_tax::fifo::TaxBrokerId;
use tf_tax::grandfather_112a::{CapitalGainsCalculator, TaxRuleWindow, compute_fy_capital_gains};
use tf_tax::reconcile::{ReconDiffKind, TaxReconDiff};
use tf_tax::setoff::{CurrentYearHeadIncomes, compute_loss_setoff};
use uuid::Uuid;
use zip::ZipArchive;

fn sample_input(diffs: Vec<TaxReconDiff>) -> CaExportPackInput {
    let cg = compute_fy_capital_gains(
        &[],
        &CapitalGainsCalculator::default(),
        TaxRuleWindow::Budget2024,
    )
    .unwrap();
    let biz = compute_business_income(&[], &[], false, false).unwrap();
    let setoff = compute_loss_setoff(
        CurrentYearHeadIncomes {
            fy_start_year: 2024,
            current_fy_filed_within_sec_139_1: true,
            ..Default::default()
        },
        &[],
    );
    let adv = estimate_advance_tax_and_interest(&AdvanceTaxInput {
        non_cg_tax_paise: 0,
        cg_tax_by_quarter_paise: [0; 4],
        cg_tax_after_mar15_paise: 0,
        tds_tcs_credit_paise: 0,
        cumulative_paid_by_due_date_paise: [0; 4],
        total_paid_by_mar31_paise: 0,
        sec_234b_months: 1,
    })
    .unwrap();
    let _ = NaiveDate::from_ymd_opt(2024, 4, 1);

    CaExportPackInput {
        pan_entity_id: Uuid::from_u128(1),
        pan_masked: "ABCDE****F".to_owned(),
        fy_label: "FY2024-25".to_owned(),
        version_num: 1,
        c10_rules_hash_hex: "a".repeat(64),
        capital_gains: cg,
        business_trades: Vec::new(),
        business_expenses: Vec::new(),
        business_summary: biz,
        setoff,
        advance_tax: adv,
        recon_diffs: diffs,
    }
}

#[test]
fn fy_lock_blocks_unresolved_diffs_and_exports_signed_8_file_zip() {
    let blocking_diff = TaxReconDiff {
        diff_id: Uuid::from_u128(99),
        pan_entity_id: Uuid::from_u128(1),
        fy_label: "FY2024-25".to_owned(),
        broker_id: TaxBrokerId::Dhan,
        diff_kind: ReconDiffKind::MissingOpeningLot,
        delta_paise: 0,
        details_json: serde_json::json!({"shortfall_qty": 10}),
        resolved: false,
    };

    let blocked = build_signed_ca_zip_pack(&sample_input(vec![blocking_diff.clone()]), None, true);
    assert!(matches!(
        blocked,
        Err(TaxExportError::UnresolvedDiffs {
            unresolved_count: 1
        })
    ));

    // Once resolved, lock & export produce exact 8-file signed ZIP!
    let mut resolved = blocking_diff;
    resolved.resolved = true;
    let sk = SigningKey::from_bytes(&[7_u8; 32]);
    let pack = build_signed_ca_zip_pack(&sample_input(vec![resolved]), Some(&sk), true).unwrap();

    assert_eq!(pack.filename, "truefill_tax_ABCDEXXXXF_FY2024-25_v1.zip");
    assert_eq!(pack.manifest.file_sha256_hex.len(), 7);
    assert!(pack.manifest.ed25519_signature_hex.is_some());

    let mut archive = ZipArchive::new(Cursor::new(&pack.zip_bytes)).unwrap();
    assert_eq!(archive.len(), 8);
    for name in CA_PACK_FILENAMES {
        assert!(archive.by_name(name).is_ok(), "missing {name} in CA ZIP");
    }
}
