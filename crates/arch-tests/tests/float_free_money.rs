#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `ARCH-09`: Float-free exact integer accounting modules (`tf-p0-f3-t3`).

#[path = "common/mod.rs"]
mod common;

use syn::visit::{self, Visit};
use syn::{ItemFn, ItemMod, Lit, TypePath};

const FLOAT_FREE_PATHS: &[&str] = &[
    "crates/tf-core/src/fixed_point.rs",
    "crates/tf-rms/src/charges.rs",
    "crates/tf-ledger/src/waterfall.rs",
    "crates/tf-ledger/src/rollups.rs",
    "crates/tf-ledger/src/timing_counterfactuals.rs",
    "crates/tf-tax/src/lib.rs",
    "crates/tf-tax/src/math.rs",
    "crates/tf-tax/src/fifo.rs",
    "crates/tf-tax/src/grandfather_112a.rs",
    "crates/tf-tax/src/corporate_actions.rs",
    "crates/tf-tax/src/business.rs",
    "crates/tf-tax/src/setoff.rs",
    "crates/tf-tax/src/advance_tax.rs",
    "crates/tf-tax/src/reconcile.rs",
    "crates/tf-tax/src/ais_tis_recon.rs",
    "crates/tf-tax/src/entity_partition.rs",
    "crates/tf-tax/src/export.rs",
    "crates/tf-tax/src/pg_store.rs",
    "services/api-gateway/src/routes/tax.rs",
    "crates/tf-screener/src/disqualify.rs",
    "crates/tf-screener/src/scorer.rs",
    "crates/tf-screener/src/edge_probe.rs",
    "crates/tf-screener/src/allocator.rs",
];

#[derive(Default)]
struct FloatVisitor {
    violations: Vec<String>,
}

impl<'ast> Visit<'ast> for FloatVisitor {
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
        visit::visit_item_fn(self, node);
    }

    fn visit_type_path(&mut self, node: &'ast TypePath) {
        if let Some(last) = node.path.segments.last()
            && (last.ident == "f32" || last.ident == "f64")
        {
            self.violations
                .push(format!("forbidden float type `{}`", last.ident));
        }
        visit::visit_type_path(self, node);
    }

    fn visit_lit(&mut self, node: &'ast Lit) {
        if let Lit::Float(f) = node {
            self.violations
                .push(format!("forbidden float literal `{f}`"));
        }
    }
}

#[test]
fn arch_09_accounting_modules_are_float_free() {
    let root = common::workspace_root();
    let mut errors = Vec::new();
    for rel in FLOAT_FREE_PATHS {
        let full = root.join(rel);
        if !full.exists() {
            continue;
        }
        let parsed = common::parse_file(&full);
        let mut v = FloatVisitor::default();
        v.visit_file(&parsed);
        for err in v.violations {
            errors.push(format!("{rel}: {err}"));
        }
    }
    assert!(
        errors.is_empty(),
        "ARCH-09 float-free violations:\n{}",
        errors.join("\n")
    );
}

#[test]
fn arch_09_negative_fixture_catches_float() {
    let bad = syn::parse_file("pub fn fee(x: f64) -> f64 { x * 0.18 }").unwrap();
    let mut v = FloatVisitor::default();
    v.visit_file(&bad);
    assert!(v.violations.len() >= 3, "got {:?}", v.violations);
}
