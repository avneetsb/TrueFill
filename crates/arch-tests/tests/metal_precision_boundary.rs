#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `ARCH-11`: Metal precision boundary keeping `Price`/`Paise` out of GPU crates (`tf-p0-f3-t4`).

#[path = "common/mod.rs"]
mod common;

use std::fs;

fn check_no_money_types(src: &str, label: &str) -> Vec<String> {
    let mut errs = Vec::new();
    for forbidden in ["Price", "Paise"] {
        if src.contains(&format!("tf_core::{forbidden}"))
            || src.contains("use tf_core::{") && src.contains(forbidden)
        {
            errs.push(format!(
                "{label}: references forbidden fixed-point type `{forbidden}`"
            ));
        }
    }
    errs
}

#[test]
fn arch_11_metal_precision_boundary_intact() {
    let root = common::workspace_root();
    let mut errors = Vec::new();

    let kernel_manifest = fs::read_to_string(root.join("crates/tf-kernel/Cargo.toml")).unwrap();
    if common::normal_and_build_deps(&kernel_manifest)
        .iter()
        .any(|d| d == "tf-sys-apple")
    {
        errors.push("tf-kernel must not directly depend on tf-sys-apple".to_owned());
    }

    let mut files = Vec::new();
    common::collect_rs_files(&root.join("crates/tf-sys-apple/src"), &mut files);
    for file in files {
        let src = fs::read_to_string(&file).unwrap();
        errors.extend(check_no_money_types(&src, &file.display().to_string()));
    }

    assert!(
        errors.is_empty(),
        "ARCH-11 Metal precision violations:\n{}",
        errors.join("\n")
    );
}

#[test]
fn arch_11_negative_fixture_catches_paise_import() {
    let errs = check_no_money_types("use tf_core::Paise;", "metal_fixture.rs");
    assert_eq!(errs.len(), 1, "got {errs:?}");
}
