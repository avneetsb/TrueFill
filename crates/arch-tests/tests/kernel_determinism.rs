#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `ARCH-01`: Pure deterministic execution kernel & domain crates (`tf-p0-f3-t1`).

#[path = "common/mod.rs"]
mod common;

use std::fs;

use syn::visit::{self, Visit};
use syn::{ExprCall, ItemFn, ItemImpl, ItemMod, UseTree};

const PURE_CRATES: &[&str] = &[
    "tf-kernel",
    "tf-oms",
    "tf-rms",
    "tf-strategy",
    "tf-position",
    "tf-regime",
    "tf-constraints",
    "tf-governance",
];

const BANNED_PATH_SEGMENTS: &[&str] = &[
    "SystemTime",
    "Instant",
    "thread_rng",
    "getrandom",
    "fastrand",
    "HashMap",
    "HashSet",
    "tokio",
    "reqwest",
    "sqlx",
    "sea_orm",
    "async_nats",
    "redis",
    "deadpool_redis",
];

const BANNED_TWO_SEGMENT: &[(&str, &str)] = &[
    ("Utc", "now"),
    ("Local", "now"),
    ("rand", "random"),
    ("std", "net"),
    ("std", "fs"),
    ("std", "env"),
    ("std", "process"),
];

const BANNED_CARGO_DEPS: &[&str] = &[
    "getrandom",
    "fastrand",
    "tokio",
    "reqwest",
    "sqlx",
    "sea-orm",
    "async-nats",
    "redis",
    "deadpool-redis",
];

#[derive(Default)]
struct DeterminismVisitor {
    violations: Vec<String>,
}

impl DeterminismVisitor {
    fn check_use_tree(&mut self, tree: &UseTree, prefix: &str) {
        match tree {
            UseTree::Path(p) => {
                let seg = p.ident.to_string();
                let full = if prefix.is_empty() {
                    seg
                } else {
                    format!("{prefix}::{seg}")
                };
                self.check_path_str(&full);
                self.check_use_tree(&p.tree, &full);
            }
            UseTree::Name(n) => {
                let seg = n.ident.to_string();
                let full = if prefix.is_empty() {
                    seg
                } else {
                    format!("{prefix}::{seg}")
                };
                self.check_path_str(&full);
            }
            UseTree::Rename(r) => {
                let seg = r.ident.to_string();
                let full = if prefix.is_empty() {
                    seg
                } else {
                    format!("{prefix}::{seg}")
                };
                self.check_path_str(&full);
            }
            UseTree::Group(g) => {
                for item in &g.items {
                    self.check_use_tree(item, prefix);
                }
            }
            UseTree::Glob(_) => self.check_path_str(prefix),
        }
    }

    fn check_path_str(&mut self, path: &str) {
        let segs: Vec<&str> = path.split("::").collect();
        for seg in &segs {
            if BANNED_PATH_SEGMENTS.contains(seg) {
                self.violations
                    .push(format!("banned symbol `{seg}` in `{path}`"));
            }
        }
        for pair in segs.windows(2) {
            if BANNED_TWO_SEGMENT.contains(&(pair[0], pair[1])) {
                self.violations.push(format!(
                    "banned path `{}::{}` in `{path}`",
                    pair[0], pair[1]
                ));
            }
        }
    }
}

impl<'ast> Visit<'ast> for DeterminismVisitor {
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

    fn visit_item_impl(&mut self, node: &'ast ItemImpl) {
        if common::is_cfg_test(&node.attrs) {
            return;
        }
        visit::visit_item_impl(self, node);
    }

    fn visit_item_use(&mut self, node: &'ast syn::ItemUse) {
        if common::is_cfg_test(&node.attrs) {
            return;
        }
        self.check_use_tree(&node.tree, "");
    }

    fn visit_path(&mut self, node: &'ast syn::Path) {
        let joined = node
            .segments
            .iter()
            .map(|s| s.ident.to_string())
            .collect::<Vec<_>>()
            .join("::");
        self.check_path_str(&joined);
        visit::visit_path(self, node);
    }

    fn visit_expr_call(&mut self, node: &'ast ExprCall) {
        visit::visit_expr_call(self, node);
    }
}

#[test]
fn arch_01_pure_crates_are_deterministic() {
    let root = common::workspace_root();
    let mut all_violations = Vec::new();

    for krate in PURE_CRATES {
        let dir = root.join("crates").join(krate);
        let manifest = fs::read_to_string(dir.join("Cargo.toml")).unwrap();
        for dep in common::normal_and_build_deps(&manifest) {
            if BANNED_CARGO_DEPS.contains(&dep.as_str()) {
                all_violations.push(format!("{krate}/Cargo.toml: banned dep `{dep}`"));
            }
        }
        let mut files = Vec::new();
        common::collect_rs_files(&dir.join("src"), &mut files);
        for file in files {
            let parsed = common::parse_file(&file);
            let mut v = DeterminismVisitor::default();
            v.visit_file(&parsed);
            for err in v.violations {
                all_violations.push(format!("{}: {err}", file.display()));
            }
        }
    }

    assert!(
        all_violations.is_empty(),
        "ARCH-01 determinism violations:\n{}",
        all_violations.join("\n")
    );
}

#[test]
fn arch_01_negative_fixture_catches_nondeterminism() {
    let bad = syn::parse_file(
        r#"
        use std::collections::HashMap;
        pub fn bad() {
            let _t = std::time::SystemTime::now();
            let _u = Utc::now();
            let _m: HashMap<u64, u64> = HashMap::new();
            let _e = std::env::args();
        }
        "#,
    )
    .unwrap();
    let mut v = DeterminismVisitor::default();
    v.visit_file(&bad);
    assert!(
        v.violations.len() >= 4,
        "expected >= 4 violations, got {:?}",
        v.violations
    );
}
