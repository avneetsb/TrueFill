#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `ARCH-14`: Compile-Time Intraday `MIS`-Only Automated Execution & Zero Manual Trade Entry
//! (`tf-p2-f13-t3`).
//!
//! Enforces two workspace-wide architectural invariants:
//! 1. Zero non-test Rust code under `crates/tf-*` and `services/*` may construct automated
//!    `ProductType::Nrml` or `ProductType::Cnc` orders (strictly permitting read-only
//!    `cnc_holdings` inspection inside `crates/tf-oms/src/primitives/smart.rs`).
//! 2. Zero `api-gateway` routes or `contracts/openapi.json` paths may expose `/orders/manual`,
//!    discretionary manual order placement, or Buy Call / Sell Call quick-ticket handlers.

#[path = "common/mod.rs"]
mod common;

use std::fs;
use std::path::Path;

use syn::visit::{self, Visit};
use syn::{ExprPath, ItemFn, ItemImpl, ItemMod};

const FORBIDDEN_MANUAL_ROUTE_TOKENS: &[&str] = &[
    "/orders/manual",
    "/api/v1/orders/manual",
    "/orders/quick-ticket",
    "orders/custom",
    "buy-call",
    "sell-call",
    "place_manual_order",
    "manual_buy_call",
    "manual_sell_call",
];

#[derive(Default)]
struct MisOnlyVisitor {
    allow_readonly_cnc_check: bool,
    violations: Vec<String>,
}

impl<'ast> Visit<'ast> for MisOnlyVisitor {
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
        let fn_name = node.sig.ident.to_string().to_ascii_lowercase();
        if fn_name.contains("manual_order")
            || fn_name == "buy_call"
            || fn_name == "sell_call"
            || fn_name.contains("quick_ticket")
        {
            self.violations
                .push(format!("forbidden manual trade handler fn `{fn_name}`"));
        }
        visit::visit_item_fn(self, node);
    }

    fn visit_item_impl(&mut self, node: &'ast ItemImpl) {
        if common::is_cfg_test(&node.attrs) {
            return;
        }
        visit::visit_item_impl(self, node);
    }

    fn visit_expr_path(&mut self, node: &'ast ExprPath) {
        let joined = node
            .path
            .segments
            .iter()
            .map(|s| s.ident.to_string())
            .collect::<Vec<_>>()
            .join("::");
        if joined.ends_with("ProductType::Nrml") {
            self.violations
                .push(format!("prohibited automated overnight product `{joined}`"));
        }
        if joined.ends_with("ProductType::Cnc") && !self.allow_readonly_cnc_check {
            self.violations
                .push(format!("prohibited automated CNC product `{joined}`"));
        }
        visit::visit_expr_path(self, node);
    }
}

fn scan_source_for_manual_routes(path: &Path, src: &str, violations: &mut Vec<String>) {
    let lower = src.to_ascii_lowercase();
    for needle in FORBIDDEN_MANUAL_ROUTE_TOKENS {
        if lower.contains(needle) {
            violations.push(format!(
                "{}: forbidden manual trade route/symbol `{needle}`",
                path.display()
            ));
        }
    }
}

#[test]
fn arch_14_mis_only_and_zero_manual_trade_endpoints() {
    let root = common::workspace_root();
    let mut violations = Vec::new();

    // 1. Scan all crates/tf-*/src and services/*/src for prohibited NRML/CNC automated builders.
    let mut scan_dirs = Vec::new();
    for parent in ["crates", "services"] {
        let dir = root.join(parent);
        if let Ok(entries) = fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if !p.is_dir() {
                    continue;
                }
                let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
                if parent == "crates" && !name.starts_with("tf-") {
                    continue;
                }
                scan_dirs.push(p.join("src"));
            }
        }
    }

    for src_dir in scan_dirs {
        let mut files = Vec::new();
        common::collect_rs_files(&src_dir, &mut files);
        for file in files {
            let file_str = file.to_string_lossy();
            let parsed = common::parse_file(&file);
            let mut v = MisOnlyVisitor {
                // Strictly allow read-only cnc_holdings inspection when closing existing CNC shares.
                allow_readonly_cnc_check: file_str
                    .ends_with("crates/tf-oms/src/primitives/smart.rs"),
                violations: Vec::new(),
            };
            v.visit_file(&parsed);
            for err in v.violations {
                violations.push(format!("{}: {err}", file.display()));
            }
        }
    }

    // 2. Scan api-gateway sources & contracts/openapi.json for forbidden manual order endpoints.
    let mut gw_files = Vec::new();
    common::collect_rs_files(&root.join("services/api-gateway/src"), &mut gw_files);
    for file in gw_files {
        let raw = fs::read_to_string(&file).unwrap();
        scan_source_for_manual_routes(&file, &raw, &mut violations);
    }

    for rel in [
        "contracts/openapi/api-gateway.json",
        "docs/openapi/truefill.v1.json",
    ] {
        let openapi_path = root.join(rel);
        assert!(
            openapi_path.exists(),
            "missing OpenAPI spec required by ARCH-14: {}",
            openapi_path.display()
        );
        let spec = fs::read_to_string(&openapi_path).unwrap();
        scan_source_for_manual_routes(&openapi_path, &spec, &mut violations);
    }

    assert!(
        violations.is_empty(),
        "ARCH-14 MIS-only / zero-manual-trade violations:\n{}",
        violations.join("\n")
    );
}

#[test]
fn arch_14_negative_fixture_catches_nrml_cnc_and_manual_trade_routes() {
    let bad_rust = syn::parse_file(
        r#"
        pub fn build_overnight() -> ProductType {
            let _a = ProductType::Nrml;
            ProductType::Cnc
        }
        pub fn place_manual_order() {}
        "#,
    )
    .unwrap();
    let mut v = MisOnlyVisitor::default();
    v.visit_file(&bad_rust);
    assert!(
        v.violations.len() >= 3,
        "expected >= 3 violations, got {:?}",
        v.violations
    );

    let mut route_violations = Vec::new();
    scan_source_for_manual_routes(
        Path::new("openapi.json"),
        r#"{ "paths": { "/api/v1/orders/manual": { "post": {} } } }"#,
        &mut route_violations,
    );
    assert!(
        !route_violations.is_empty(),
        "negative fixture must reject /api/v1/orders/manual"
    );
}
