#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `ARCH-02`: Exact 2-crate `unsafe` quarantine allowlist (`tf-p0-f3-t1`).

#[path = "common/mod.rs"]
mod common;

use std::fs;

use syn::visit::{self, Visit};
use syn::{ItemFn, ItemMod, Visibility};

const UNSAFE_ALLOWLIST: &[&str] = &["tf-sys-apple", "tf-shm"];

struct PubUnsafeVisitor {
    violations: Vec<String>,
}

impl<'ast> Visit<'ast> for PubUnsafeVisitor {
    fn visit_item_mod(&mut self, node: &'ast ItemMod) {
        if common::is_cfg_test(&node.attrs) {
            return;
        }
        visit::visit_item_mod(self, node);
    }

    fn visit_item_fn(&mut self, node: &'ast ItemFn) {
        if common::is_cfg_test(&node.attrs) {
            return;
        }
        if node.sig.unsafety.is_some() && matches!(node.vis, Visibility::Public(_)) {
            self.violations
                .push(format!("pub unsafe fn `{}`", node.sig.ident));
        }
        visit::visit_item_fn(self, node);
    }
}

fn check_quarantined_source(src: &str, label: &str) -> Vec<String> {
    let mut errs = Vec::new();
    let parsed = syn::parse_file(src).unwrap();
    let mut v = PubUnsafeVisitor {
        violations: Vec::new(),
    };
    v.visit_file(&parsed);
    for err in v.violations {
        errs.push(format!("{label}: {err}"));
    }
    errs
}

#[test]
fn arch_02_only_two_leaf_crates_allow_unsafe() {
    let meta = common::load_metadata();
    let mut errors = Vec::new();

    for pkg in &meta.packages {
        let name = pkg.name.as_str();
        let manifest_path = pkg.manifest_path.as_std_path();
        let manifest = fs::read_to_string(manifest_path).unwrap();
        let is_quarantined = UNSAFE_ALLOWLIST.contains(&name);

        if is_quarantined {
            let lib_rs = manifest_path.parent().unwrap().join("src/lib.rs");
            let lib_src = fs::read_to_string(&lib_rs).unwrap();
            if !lib_src.contains("#![deny(unsafe_op_in_unsafe_fn)]") {
                errors.push(format!("{name}: missing #![deny(unsafe_op_in_unsafe_fn)]"));
            }
            if !lib_src.contains("#![deny(clippy::undocumented_unsafe_blocks)]") {
                errors.push(format!(
                    "{name}: missing #![deny(clippy::undocumented_unsafe_blocks)]"
                ));
            }
            let mut files = Vec::new();
            common::collect_rs_files(&manifest_path.parent().unwrap().join("src"), &mut files);
            for file in files {
                let src = fs::read_to_string(&file).unwrap();
                errors.extend(check_quarantined_source(&src, &file.display().to_string()));
            }
        } else {
            let inherits_workspace = manifest.contains("[lints]\nworkspace = true")
                || manifest.contains("[lints]\r\nworkspace = true");
            let has_forbid = manifest.contains("unsafe_code = \"forbid\"");
            if !inherits_workspace && !has_forbid {
                errors.push(format!(
                    "{name}: must inherit [lints] workspace = true or forbid unsafe_code"
                ));
            }
            if manifest.contains("unsafe_code = \"allow\"")
                || manifest.contains("unsafe_code = \"warn\"")
            {
                errors.push(format!("{name}: unauthorized unsafe_code relaxation"));
            }
        }
    }

    assert!(
        errors.is_empty(),
        "ARCH-02 unsafe quarantine violations:\n{}",
        errors.join("\n")
    );
}

#[test]
fn arch_02_negative_fixture_catches_pub_unsafe_fn() {
    let errs = check_quarantined_source("pub unsafe fn leak(ptr: *const u8) {}", "fixture.rs");
    assert_eq!(errs.len(), 1, "expected 1 violation, got {errs:?}");
}
