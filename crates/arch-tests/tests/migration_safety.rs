#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `ARCH-07`: Reversible SeaORM migration and domain SQL invariant checks (`tf-p0-f3-t3`).

#[path = "common/mod.rs"]
mod common;

use std::fs;

fn check_migration_text(name: &str, src: &str) -> Vec<String> {
    let mut errs = Vec::new();
    if !src.contains("async fn up(") {
        errs.push(format!("{name}: missing async fn up("));
    }
    if !src.contains("async fn down(") {
        errs.push(format!("{name}: missing async fn down("));
    }
    let up_body = src.split("async fn down(").next().unwrap_or(src);
    if up_body.contains("DROP TABLE") || up_body.contains("TRUNCATE ") {
        errs.push(format!(
            "{name}: destructive DROP TABLE or TRUNCATE in up()"
        ));
    }
    if src.contains("CREATE TABLE IF NOT EXISTS tax_trade_fills") {
        if !src.contains("CHECK (mode = 'LIVE')") {
            errs.push(format!(
                "{name}: tax_trade_fills missing CHECK (mode = 'LIVE')"
            ));
        }
        if !src.contains("CHECK (is_virtual_netting = FALSE)") {
            errs.push(format!(
                "{name}: tax_trade_fills missing CHECK (is_virtual_netting = FALSE)"
            ));
        }
    }
    if name.starts_with("m0032_tf_journal_hardening") {
        if !src.contains("ENABLE ROW LEVEL SECURITY") {
            errs.push(format!("{name}: missing ENABLE ROW LEVEL SECURITY"));
        }
        if !src.contains("insufficient_privilege") {
            errs.push(format!(
                "{name}: missing financial immutability trigger ERRCODE"
            ));
        }
    }
    errs
}

#[test]
fn arch_07_migrations_reversible_and_safe() {
    let root = common::workspace_root();
    let mig_dir = root.join("crates/app-migrations/src");
    let mut files = Vec::new();
    common::collect_rs_files(&mig_dir, &mut files);
    let mut count = 0usize;
    let mut errors = Vec::new();
    for file in files {
        let base = file.file_name().unwrap().to_string_lossy();
        if !base.starts_with('m') || !base.ends_with(".rs") {
            continue;
        }
        count += 1;
        let src = fs::read_to_string(&file).unwrap();
        errors.extend(check_migration_text(&base, &src));
    }
    assert!(count >= 6, "expected at least m0001..m0006, got {count}");
    assert!(
        errors.is_empty(),
        "ARCH-07 migration violations:\n{}",
        errors.join("\n")
    );
}

#[test]
fn arch_07_negative_fixture_catches_destructive_up() {
    let errs = check_migration_text(
        "m9999_bad.rs",
        "async fn up() { DROP TABLE foo; } async fn down() {}",
    );
    assert_eq!(errs.len(), 1, "got {errs:?}");
}
