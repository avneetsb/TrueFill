#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `ARCH-13`: Screener `ActiveUniverseSnapshot` boundary and `host_session_locks` guard (`tf-p0-f3-t4`).

#[path = "common/mod.rs"]
mod common;

use std::fs;

use syn::visit::{self, Visit};
use syn::{ItemMod, Path, UseTree};

#[derive(Default)]
struct RegistryImportVisitor {
    found: bool,
}

impl RegistryImportVisitor {
    fn check_tree(&mut self, tree: &UseTree, prefix: &str) {
        match tree {
            UseTree::Path(p) => {
                let seg = p.ident.to_string();
                let next = if prefix.is_empty() {
                    seg
                } else {
                    format!("{prefix}::{seg}")
                };
                if next.contains("tf_ledger::registry") {
                    self.found = true;
                }
                self.check_tree(&p.tree, &next);
            }
            UseTree::Group(g) => {
                for item in &g.items {
                    self.check_tree(item, prefix);
                }
            }
            UseTree::Name(n) => {
                let full = format!("{prefix}::{}", n.ident);
                if full.contains("tf_ledger::registry") {
                    self.found = true;
                }
            }
            UseTree::Rename(r) => {
                let full = format!("{prefix}::{}", r.ident);
                if full.contains("tf_ledger::registry") {
                    self.found = true;
                }
            }
            UseTree::Glob(_) => {
                if prefix.contains("tf_ledger::registry") {
                    self.found = true;
                }
            }
        }
    }
}

impl<'ast> Visit<'ast> for RegistryImportVisitor {
    fn visit_item_mod(&mut self, node: &'ast ItemMod) {
        if common::is_cfg_test(&node.attrs) {
            return;
        }
        visit::visit_item_mod(self, node);
    }

    fn visit_item_use(&mut self, node: &'ast syn::ItemUse) {
        if common::is_cfg_test(&node.attrs) {
            return;
        }
        self.check_tree(&node.tree, "");
    }

    fn visit_path(&mut self, node: &'ast Path) {
        let joined = node
            .segments
            .iter()
            .map(|s| s.ident.to_string())
            .collect::<Vec<_>>()
            .join("::");
        if joined.contains("tf_ledger::registry") {
            self.found = true;
        }
        visit::visit_path(self, node);
    }
}

fn check_screener_isolation(manifest: &str, src: &str) -> Vec<&'static str> {
    let mut errs = Vec::new();
    if common::normal_and_build_deps(manifest)
        .iter()
        .any(|d| d == "tf-ledger")
    {
        errs.push("tf-screener must not depend on tf-ledger");
    }
    let parsed = syn::parse_file(src).unwrap();
    let mut v = RegistryImportVisitor::default();
    v.visit_file(&parsed);
    if v.found {
        errs.push("tf-screener must not import tf_ledger::registry");
    }
    errs
}

#[test]
fn arch_13_screener_isolated_from_registry() {
    let root = common::workspace_root();
    let manifest = fs::read_to_string(root.join("crates/tf-screener/Cargo.toml")).unwrap();
    let mut files = Vec::new();
    common::collect_rs_files(&root.join("crates/tf-screener/src"), &mut files);
    let mut errors = Vec::new();
    for f in files {
        let src = fs::read_to_string(&f).unwrap();
        for e in check_screener_isolation(&manifest, &src) {
            errors.push(format!("{}: {e}", f.display()));
        }
    }

    for daemon in [
        "services/market-ingestor/src/main.rs",
        "services/trading-engine/src/main.rs",
        "bins/tf-watchdog/src/main.rs",
    ] {
        let p = root.join(daemon);
        if p.exists() {
            let src = fs::read_to_string(&p).unwrap();
            if !src.contains("host_session_locks") {
                errors.push(format!(
                    "{daemon}: missing RACE-19 host_session_locks pre-flight check"
                ));
            }
        }
    }

    assert!(
        errors.is_empty(),
        "ARCH-13 screener boundary violations:\n{}",
        errors.join("\n")
    );
}

#[test]
fn arch_13_negative_fixture_catches_registry_leak() {
    let errs = check_screener_isolation(
        "[dependencies]\ntf-ledger = { path = \"../tf-ledger\" }\n",
        "use tf_ledger::registry::Claim;",
    );
    assert_eq!(errs.len(), 2, "got {errs:?}");
}
