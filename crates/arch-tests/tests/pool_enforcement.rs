#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `ARCH-05`: Mandatory centralized connection pooling via `app-pools` (`tf-p0-f3-t2`).

#[path = "common/mod.rs"]
mod common;

use syn::visit::{self, Visit};
use syn::{ItemFn, ItemMod, Path};

const FORBIDDEN_CONSTRUCTORS: &[(&str, &str)] = &[
    ("PgPoolOptions", "new"),
    ("Database", "connect"),
    ("deadpool_redis", "Config"),
    ("Client", "open"),
    ("async_nats", "connect"),
];

#[derive(Default)]
struct PoolVisitor {
    violations: Vec<String>,
}

impl<'ast> Visit<'ast> for PoolVisitor {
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

    fn visit_path(&mut self, node: &'ast Path) {
        let segs: Vec<String> = node.segments.iter().map(|s| s.ident.to_string()).collect();
        for pair in segs.windows(2) {
            if FORBIDDEN_CONSTRUCTORS.contains(&(pair[0].as_str(), pair[1].as_str())) {
                self.violations.push(format!(
                    "direct pool constructor `{}::{}`",
                    pair[0], pair[1]
                ));
            }
        }
        visit::visit_path(self, node);
    }
}

#[test]
fn arch_05_no_raw_pool_constructors_outside_app_pools() {
    let root = common::workspace_root();
    let mut errors = Vec::new();
    for dir in ["crates", "services"] {
        let mut files = Vec::new();
        common::collect_rs_files(&root.join(dir), &mut files);
        for file in files {
            let rel = file.strip_prefix(&root).unwrap().to_string_lossy();
            if rel.starts_with("crates/app-pools/")
                || rel.starts_with("crates/arch-tests/")
                || rel.starts_with("crates/app-testkit/")
            {
                continue;
            }
            let parsed = common::parse_file(&file);
            let mut v = PoolVisitor::default();
            v.visit_file(&parsed);
            for err in v.violations {
                errors.push(format!("{rel}: {err}"));
            }
        }
    }
    assert!(
        errors.is_empty(),
        "ARCH-05 pool enforcement violations:\n{}",
        errors.join("\n")
    );
}

#[test]
fn arch_05_negative_fixture_catches_raw_pool() {
    let bad = syn::parse_file(
        r#"
        pub async fn bad() {
            let _ = Database::connect("postgres://localhost").await;
            let _ = async_nats::connect("nats://localhost").await;
        }
        "#,
    )
    .unwrap();
    let mut v = PoolVisitor::default();
    v.visit_file(&bad);
    assert_eq!(v.violations.len(), 2, "got {:?}", v.violations);
}
