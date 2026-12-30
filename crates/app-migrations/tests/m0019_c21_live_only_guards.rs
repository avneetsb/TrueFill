#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `tf-p4-f6-t1`: Verify `m0019` C21 8-table Indian tax migration, live-only/non-virtual
//! CHECK constraints, broker_id IN (1, 2, 3), ISIN regex, dedup_sha256 UNIQUE, partial open
//! FIFO lot index, and reverse FK drop order in `down()`.

const M0019_SRC: &str = include_str!("../src/m0019_tf_c21_indian_itr_tax.rs");

#[test]
fn m0019_c21_eight_tables_live_only_and_constraints_verified() {
    let up = M0019_SRC.split("async fn down(").next().unwrap_or("");
    for required in [
        "CREATE TABLE IF NOT EXISTS tax_entities",
        "CREATE TABLE IF NOT EXISTS tax_trade_fills",
        "CONSTRAINT chk_tax_fills_live_only CHECK (mode = 'LIVE')",
        "CONSTRAINT chk_tax_fills_no_virtual_netting CHECK (is_virtual_netting = FALSE)",
        "CHECK (broker_id IN (1, 2, 3))",
        "CHECK (segment <> 'EQ_DELIVERY' OR (isin IS NOT NULL AND isin ~ '^IN[A-Z0-9]{10}$'))",
        "dedup_sha256       BYTEA NOT NULL UNIQUE",
        "CREATE TABLE IF NOT EXISTS tax_fifo_lots",
        "CREATE INDEX IF NOT EXISTS idx_tax_fifo_open",
        "ON tax_fifo_lots (pan_entity_id, isin, buy_date_ist ASC) WHERE remaining_qty > 0",
        "CREATE TABLE IF NOT EXISTS tax_matched_disposals",
        "CREATE TABLE IF NOT EXISTS tax_business_pnl",
        "CREATE TABLE IF NOT EXISTS tax_business_expenses",
        "CREATE TABLE IF NOT EXISTS tax_recon_diffs",
        "CREATE TABLE IF NOT EXISTS tax_fy_snapshots",
        "UNIQUE (pan_entity_id, fy_label, version_num)",
    ] {
        assert!(
            up.contains(required),
            "missing required m0019 DDL fragment: {required}"
        );
    }

    let down = M0019_SRC.split("async fn down(").nth(1).unwrap_or("");
    let drop_order = [
        "DROP TABLE IF EXISTS tax_fy_snapshots;",
        "DROP TABLE IF EXISTS tax_recon_diffs;",
        "DROP TABLE IF EXISTS tax_business_expenses;",
        "DROP TABLE IF EXISTS tax_business_pnl;",
        "DROP TABLE IF EXISTS tax_matched_disposals;",
        "DROP TABLE IF EXISTS tax_fifo_lots;",
        "DROP TABLE IF EXISTS tax_trade_fills;",
        "DROP TABLE IF EXISTS tax_entities;",
    ];
    let mut prev = 0_usize;
    for stmt in drop_order {
        let pos = down
            .find(stmt)
            .unwrap_or_else(|| panic!("missing down() statement: {stmt}"));
        assert!(pos >= prev, "down() drop order violated at {stmt}");
        prev = pos;
    }
}
