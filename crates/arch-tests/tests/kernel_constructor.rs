#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `ARCH-08`: Mandatory safety parameters on `Kernel::new` and zero `Default` impl (`tf-p0-f3-t3`).

#[path = "common/mod.rs"]
mod common;

use quote::ToTokens;
use syn::visit::{self, Visit};
use syn::{ImplItem, ItemImpl};

const REQUIRED_PARAMS: &[&str] = &[
    "PolicySet",
    "CertCache",
    "WatchdogShmRegion",
    "RulesSnapshot",
    "SpanSnapshot",
];

#[derive(Default)]
struct KernelVisitor {
    violations: Vec<String>,
}

impl<'ast> Visit<'ast> for KernelVisitor {
    fn visit_item_impl(&mut self, node: &'ast ItemImpl) {
        if common::is_cfg_test(&node.attrs) {
            return;
        }
        let self_ty = node.self_ty.to_token_stream().to_string();
        if self_ty.trim() == "Kernel" {
            if let Some((_, trait_path, _)) = &node.trait_
                && trait_path.to_token_stream().to_string().contains("Default")
            {
                self.violations
                    .push("forbidden `impl Default for Kernel`".to_owned());
            }
            for item in &node.items {
                if let ImplItem::Fn(func) = item
                    && func.sig.ident == "new"
                {
                    let sig = func.sig.inputs.to_token_stream().to_string();
                    for req in REQUIRED_PARAMS {
                        if !sig.contains(req) {
                            self.violations
                                .push(format!("Kernel::new missing mandatory param `{req}`"));
                        }
                    }
                }
            }
        }
        visit::visit_item_impl(self, node);
    }
}

#[test]
fn arch_08_kernel_constructor_safety_contract() {
    let root = common::workspace_root();
    let mut files = Vec::new();
    common::collect_rs_files(&root.join("crates/tf-kernel/src"), &mut files);
    let mut violations = Vec::new();
    for file in files {
        let parsed = common::parse_file(&file);
        let mut v = KernelVisitor::default();
        v.visit_file(&parsed);
        for err in v.violations {
            violations.push(format!("{}: {err}", file.display()));
        }
    }
    assert!(
        violations.is_empty(),
        "ARCH-08 Kernel constructor violations:\n{}",
        violations.join("\n")
    );
}

#[test]
fn arch_08_negative_fixture_catches_default_and_missing_params() {
    let bad = syn::parse_file(
        r#"
        impl Default for Kernel { fn default() -> Self { todo!() } }
        impl Kernel { pub fn new(policy: PolicySet) -> Self { todo!() } }
        "#,
    )
    .unwrap();
    let mut v = KernelVisitor::default();
    v.visit_file(&bad);
    assert!(v.violations.len() >= 5, "got {:?}", v.violations);
}
