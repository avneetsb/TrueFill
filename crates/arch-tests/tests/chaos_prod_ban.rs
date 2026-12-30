#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `ARCH-03`: `tf-chaos` banned from all production binaries (`tf-p0-f3-t1`).

#[path = "common/mod.rs"]
mod common;

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use cargo_metadata::DependencyKind;

fn find_transitive_dep(adj: &BTreeMap<String, Vec<String>>, start: &str, target: &str) -> bool {
    let mut visited = BTreeSet::new();
    let mut q = VecDeque::new();
    q.push_back(start.to_owned());
    while let Some(curr) = q.pop_front() {
        if !visited.insert(curr.clone()) {
            continue;
        }
        if curr == target {
            return true;
        }
        if let Some(nexts) = adj.get(&curr) {
            for next in nexts {
                q.push_back(next.clone());
            }
        }
    }
    false
}

#[test]
fn arch_03_tf_chaos_banned_from_production_binaries() {
    let meta = common::load_metadata();
    let mut adj: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut prod_bins = Vec::new();

    for pkg in &meta.packages {
        let deps = pkg
            .dependencies
            .iter()
            .filter(|d| matches!(d.kind, DependencyKind::Normal | DependencyKind::Build))
            .map(|d| d.name.clone())
            .collect();
        adj.insert(pkg.name.to_string(), deps);

        let is_bin = pkg.targets.iter().any(|t| t.is_bin());
        if is_bin && pkg.name.as_str() != "tf-chaos-runner" {
            prod_bins.push(pkg.name.to_string());
        }
    }

    let violations: Vec<String> = prod_bins
        .into_iter()
        .filter(|b| find_transitive_dep(&adj, b, "tf-chaos"))
        .collect();

    assert!(
        violations.is_empty(),
        "ARCH-03: production binaries transitively depend on tf-chaos: {violations:?}"
    );
}

#[test]
fn arch_03_negative_fixture_detects_transitive_edge() {
    let mut adj = BTreeMap::new();
    adj.insert("tf-trading-engine".to_owned(), vec!["tf-kernel".to_owned()]);
    adj.insert("tf-kernel".to_owned(), vec!["tf-chaos".to_owned()]);
    assert!(find_transitive_dep(&adj, "tf-trading-engine", "tf-chaos"));
    assert!(!find_transitive_dep(&adj, "tf-trading-engine", "tf-tax"));
}
