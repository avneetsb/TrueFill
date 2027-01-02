#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Unit tests verifying `m0040` Indian ITR Tax hardening migration DDL,
//! immutability trigger, RBAC revokes, and clean reversible `down()`.

const M0040_SRC: &str = include_str!("../src/m0040_tf_tax_hardening.rs");

#[test]
fn m0040_tax_hardening_ddl_trigger_rbac_and_down_order() {
    let mut parts = M0040_SRC.split("async fn down(");
    let up = parts.next().unwrap_or("");
    let down = parts.next().unwrap_or("");
    assert!(!down.is_empty(), "m0040 missing down()");

    for required in [
        "entity_code TEXT NOT NULL DEFAULT 'PRIMARY'",
        "masked_pan TEXT NOT NULL DEFAULT 'ABCDE****F'",
        "openbao_secret_ref TEXT NOT NULL DEFAULT 'secret/truefill/tax/primary_pan'",
        "opted_out_44ad_prior_5y BOOLEAN NOT NULL DEFAULT FALSE",
        "taxpayer_surcharge_slab_bps INT NOT NULL DEFAULT 0",
        "idx_tax_entities_code",
        "itr_ack_number TEXT",
        "amendment_reason TEXT",
        "pack_size_bytes BIGINT NOT NULL DEFAULT 0",
        "resolution_action TEXT",
        "resolved_at TIMESTAMPTZ",
        "vendor_name TEXT NOT NULL DEFAULT ''",
        "invoice_ref TEXT NOT NULL DEFAULT ''",
        "status TEXT NOT NULL DEFAULT 'POSTED'",
        "tf_guard_tax_fy_snapshots_immutable()",
        "trg_tax_fy_snapshots_immutable",
        "SUPERSEDED_BY_AMENDMENT",
        "tax_fy_snapshots is strictly immutable",
        "CREATE TABLE IF NOT EXISTS tax_advance_challans",
        "CREATE TABLE IF NOT EXISTS tax_carry_forward_losses",
        "CREATE TABLE IF NOT EXISTS tax_ais_tis_reconciliations",
        "CREATE TABLE IF NOT EXISTS tax_fy_settings",
        "CHECK (quarter BETWEEN 1 AND 5)",
        "TO tf_tax_role",
        "FROM tf_paper_role",
        "FROM tf_autofactory_role",
        "FROM tf_autofactory_ro",
    ] {
        assert!(up.contains(required), "m0040 up() missing: {required}");
    }

    assert!(
        !up.contains("DROP TABLE") && !up.contains("TRUNCATE "),
        "m0040 up() must not contain destructive DDL"
    );

    let drop_order = [
        "DROP TABLE IF EXISTS tax_fy_settings;",
        "DROP TABLE IF EXISTS tax_ais_tis_reconciliations;",
        "DROP TABLE IF EXISTS tax_carry_forward_losses;",
        "DROP TABLE IF EXISTS tax_advance_challans;",
        "DROP TRIGGER IF EXISTS trg_tax_fy_snapshots_immutable ON tax_fy_snapshots;",
        "DROP FUNCTION IF EXISTS tf_guard_tax_fy_snapshots_immutable();",
    ];
    let mut prev = 0_usize;
    for stmt in drop_order {
        let pos = down
            .find(stmt)
            .unwrap_or_else(|| panic!("m0040 down() missing: {stmt}"));
        assert!(pos >= prev, "m0040 down() order wrong at: {stmt}");
        prev = pos;
    }
}
