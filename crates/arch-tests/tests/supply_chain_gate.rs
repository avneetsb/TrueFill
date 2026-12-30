#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `ARCH-12`: Layer hygiene, `publish = false`, zero non-test lint suppressions (`tf-p0-f3-t4`).

#[path = "common/mod.rs"]
mod common;

use std::collections::BTreeSet;
use std::fs;

#[test]
fn arch_12_supply_chain_and_layer_hygiene() {
    let meta = common::load_metadata();
    let root = common::workspace_root();
    let mut service_names = BTreeSet::new();
    let mut errors = Vec::new();

    for pkg in &meta.packages {
        let manifest_path = pkg.manifest_path.as_std_path();
        if manifest_path.starts_with(root.join("services")) {
            service_names.insert(pkg.name.to_string());
        }
        let manifest = fs::read_to_string(manifest_path).unwrap();
        if !manifest.contains("publish = false") {
            errors.push(format!("{}: missing publish = false", pkg.name));
        }
    }

    for pkg in &meta.packages {
        let manifest_path = pkg.manifest_path.as_std_path();
        let is_crate = manifest_path.starts_with(root.join("crates"));
        let is_service = manifest_path.starts_with(root.join("services"));
        for dep in &pkg.dependencies {
            if is_crate && service_names.contains(dep.name.as_str()) {
                errors.push(format!(
                    "crate `{}` depends on service `{}`",
                    pkg.name, dep.name
                ));
            }
            if is_service && dep.name != pkg.name && service_names.contains(dep.name.as_str()) {
                errors.push(format!(
                    "service `{}` cross-imports service `{}`",
                    pkg.name, dep.name
                ));
            }
        }
        let src_dir = manifest_path.parent().unwrap().join("src");
        let mut files = Vec::new();
        common::collect_rs_files(&src_dir, &mut files);
        for file in files {
            if file.to_string_lossy().contains("crates/arch-tests/") {
                continue;
            }
            let src = fs::read_to_string(&file).unwrap();
            let prod_src = src.split("#[cfg(test)]").next().unwrap_or(&src);
            for banned in [
                "allow(clippy::unwrap_used",
                "allow(clippy::expect_used",
                "allow(clippy::panic",
            ] {
                if prod_src.contains(banned) {
                    errors.push(format!(
                        "{}: non-test suppression `{banned}`",
                        file.display()
                    ));
                }
            }
        }
    }

    assert!(
        errors.is_empty(),
        "ARCH-12 supply chain / layering violations:\n{}",
        errors.join("\n")
    );
}
