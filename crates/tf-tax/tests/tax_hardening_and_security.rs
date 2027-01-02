#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Hardening & security tests for `tf-tax`:
//! - CSV/XLSX formula-injection neutralization
//! - FY label validation
//! - FY2024-25 vs FY2025-26 Sec 115BAC slab tax math (exact integer paise)
//! - Signed CA ZIP pack roundtrip + tamper detection (`verify_ca_zip_pack`)

use std::collections::BTreeMap;

use chrono::NaiveDate;
use ed25519_dalek::SigningKey;
use tf_tax::advance_tax::{
    AdvanceTaxInput, estimate_advance_tax_and_interest, estimate_indian_slab_tax_paise,
};
use tf_tax::business::{BusinessTradeRow, compute_business_income};
use tf_tax::export::{CaExportPackInput, build_signed_ca_zip_pack, verify_ca_zip_pack};
use tf_tax::grandfather_112a::{CapitalGainsCalculator, TaxRuleWindow, compute_fy_capital_gains};
use tf_tax::math::{TaxRegime, sanitize_csv_text_cell, sanitize_xlsx_text_cell, validate_fy_label};
use tf_tax::setoff::{CurrentYearHeadIncomes, compute_loss_setoff};
use uuid::Uuid;

#[test]
fn formula_injection_cells_are_neutralized_and_fy_labels_validated() {
    assert_eq!(
        sanitize_csv_text_cell("=CMD|' /C calc'!A0"),
        "'=CMD|' /C calc'!A0"
    );
    assert_eq!(sanitize_csv_text_cell("+1+1"), "'+1+1");
    assert_eq!(sanitize_csv_text_cell("-2+3"), "'-2+3");
    assert_eq!(sanitize_csv_text_cell("@SUM(A1:A2)"), "'@SUM(A1:A2)");
    assert_eq!(
        sanitize_xlsx_text_cell("=HYPERLINK(\"http://evil\")"),
        "'=HYPERLINK(\"http://evil\")"
    );
    assert_eq!(sanitize_csv_text_cell("RELIANCE"), "RELIANCE");

    assert!(validate_fy_label("FY2024-25").is_ok());
    assert!(validate_fy_label("FY2025-26").is_ok());
    assert!(validate_fy_label("2024-25").is_err());
    assert!(validate_fy_label("FY2024-26").is_err());
    assert!(validate_fy_label("FY2025-26/../etc").is_err());
}

#[test]
fn indian_slab_tax_fy24_vs_fy25_exact_integer_paise() {
    // FY2025-26 New Regime: 0-4L 0%, 4-8L 5%, 8-12L 10%, 12-16L 15%
    // On ₹16,00,000 (160_000_000 paise): 0 + 20k + 40k + 60k = ₹1,20,000 base + 4% cess = ₹1,24,800
    let fy25 = estimate_indian_slab_tax_paise(160_000_000, TaxRegime::New115bac, 2025, 0).unwrap();
    assert_eq!(fy25.base_tax_paise, 12_000_000);
    assert_eq!(fy25.cess_paise, 480_000);
    assert_eq!(fy25.total_slab_tax_paise, 12_480_000);

    // FY2024-25 New Regime: 0-3L 0%, 3-7L 5%, 7-10L 10%, 10-12L 15%, 12-15L 20%, >15L 30%
    let fy24 = estimate_indian_slab_tax_paise(160_000_000, TaxRegime::New115bac, 2024, 0).unwrap();
    assert!(fy24.total_slab_tax_paise > fy25.total_slab_tax_paise);
}

#[test]
fn signed_ca_zip_verifies_and_catches_tampering() {
    let key = SigningKey::from_bytes(&[0x42_u8; 32]);
    let vk = key.verifying_key();
    let cg = compute_fy_capital_gains(
        &[],
        &CapitalGainsCalculator::default(),
        TaxRuleWindow::Budget2024,
    )
    .unwrap();
    let biz = compute_business_income(
        &[BusinessTradeRow {
            business_head: tf_tax::business::BusinessHead::SpeculativeIntraday,
            instrument_id: "NSE:RELIANCE".to_owned(),
            close_date_ist: NaiveDate::from_ymd_opt(2025, 6, 10).unwrap(),
            gross_pnl_paise: 500_000,
            option_sale_premium_paise: 0,
            stt_ctt_paise: 10_000,
            other_charges_paise: 5_000,
            is_itm_physical_delivery: false,
        }],
        &[],
        false,
        false,
    )
    .unwrap();
    let setoff = compute_loss_setoff(
        CurrentYearHeadIncomes {
            fy_start_year: 2025,
            stcg_paise: 0,
            ltcg_paise: 0,
            speculative_paise: biz.speculative_net_pnl_paise,
            non_speculative_paise: 0,
            current_fy_filed_within_sec_139_1: true,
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
        sec_234b_months: 0,
    })
    .unwrap();
    let input = CaExportPackInput {
        pan_entity_id: Uuid::from_u128(1),
        pan_masked: "ABCDE****F".to_owned(),
        fy_label: "FY2025-26".to_owned(),
        version_num: 1,
        rules_hash_hex: "aa".repeat(32),
        capital_gains: cg,
        business_trades: Vec::new(),
        business_expenses: Vec::new(),
        business_summary: biz,
        setoff,
        advance_tax: adv,
        recon_diffs: Vec::new(),
    };

    let pack = build_signed_ca_zip_pack(&input, Some(&key), false).unwrap();
    assert_eq!(pack.files.len(), 8);
    let _ = BTreeMap::<String, Vec<u8>>::new();

    let ok = verify_ca_zip_pack(
        &pack.zip_bytes,
        Some(&pack.manifest.pack_digest_sha256_hex),
        Some(&vk),
    )
    .unwrap();
    assert!(ok.all_digests_valid);
    assert_eq!(ok.ed25519_valid, Some(true));
    assert_eq!(ok.file_count, 8);

    // Wrong digest must fail verification.
    let bad = verify_ca_zip_pack(&pack.zip_bytes, Some(&"00".repeat(32)), Some(&vk));
    assert!(bad.is_err());
}
