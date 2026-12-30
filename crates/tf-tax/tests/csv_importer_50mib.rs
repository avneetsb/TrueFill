#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `tf-p4-f6-t5`: Broker tradebook CSV importer (`Dhan`, `Zerodha`, `Fyers`, normalized),
//! SHA-256 deduplication, `> ₹1.00` discrepancy detection, ISIN regex check, and `50 MiB` cap.

use std::collections::{BTreeMap, BTreeSet};

use tf_tax::reconcile::{
    BrokerCsvFormat, CsvImportError, MAX_CSV_IMPORT_BYTES, ReconDiffKind, import_broker_csv,
};
use uuid::Uuid;

#[test]
fn csv_importer_deduplicates_detects_gt_1_inr_diffs_and_enforces_50mib_limit() {
    let pan = Uuid::from_u128(9);
    let csv = concat!(
        "symbol,isin,segment,side,quantity,price,trade_date,trade_id,order_id,brokerage,stt\n",
        "RELIANCE,INE002A01018,EQ_DELIVERY,BUY,100,1400.00,2024-06-10,TRD-1,ORD-1,20.00,140.00\n",
        "RELIANCE,INE002A01018,EQ_DELIVERY,BUY,100,1400.00,2024-06-10,TRD-1,ORD-1,20.00,140.00\n",
        "TCS,INE467B01029,EQ_DELIVERY,SELL,10,4000.00,2024-09-12,TRD-2,ORD-2,20.00,40.00\n",
    );

    let mut dedup = BTreeSet::new();
    let mut truefill_gross = BTreeMap::new();
    // TRD-1 matches within ₹0.50 (50 paise <= 100 paise -> no diff)
    truefill_gross.insert("TRD-1".to_owned(), 14_000_050);
    // TRD-2 diverges by ₹15.00 (1_500 paise > 100 paise -> flags AMOUNT_DIFF_GT_1INR)
    truefill_gross.insert("TRD-2".to_owned(), 3_998_500);

    let rep = import_broker_csv(
        csv.as_bytes(),
        BrokerCsvFormat::Zerodha,
        pan,
        "FY2024-25",
        &mut dedup,
        &truefill_gross,
    )
    .unwrap();

    assert_eq!(rep.inserted, 2);
    assert_eq!(rep.skipped_duplicates, 1);
    assert_eq!(rep.new_diffs, 1);
    assert_eq!(rep.diffs[0].diff_kind, ReconDiffKind::AmountDiffGt1Inr);
    assert_eq!(rep.diffs[0].delta_paise, 1_500);

    // Re-importing the exact same CSV yields 0 inserted and 3 skipped duplicates!
    let rep2 = import_broker_csv(
        csv.as_bytes(),
        BrokerCsvFormat::Zerodha,
        pan,
        "FY2024-25",
        &mut dedup,
        &truefill_gross,
    )
    .unwrap();
    assert_eq!(rep2.inserted, 0);
    assert_eq!(rep2.skipped_duplicates, 3);

    // Invalid ISIN on EQ_DELIVERY fails cleanly.
    let bad_isin = "symbol,isin,segment,side,quantity,price,trade_date\nRELIANCE,INVALID,EQ_DELIVERY,BUY,10,1400,2024-06-10\n";
    assert!(matches!(
        import_broker_csv(
            bad_isin.as_bytes(),
            BrokerCsvFormat::Dhan,
            pan,
            "FY2024-25",
            &mut dedup,
            &truefill_gross
        ),
        Err(CsvImportError::InvalidRow { .. })
    ));

    // > 50 MiB payload rejected pre-parse with PayloadTooLarge!
    let huge = vec![b'a'; MAX_CSV_IMPORT_BYTES + 1];
    assert!(matches!(
        import_broker_csv(
            &huge,
            BrokerCsvFormat::Fyers,
            pan,
            "FY2024-25",
            &mut dedup,
            &truefill_gross
        ),
        Err(CsvImportError::PayloadTooLarge { .. })
    ));
}
