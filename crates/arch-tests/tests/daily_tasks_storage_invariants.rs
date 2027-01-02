#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Architecture & security invariants for Daily Tasks & Storage (`06.1`–`06.9`).

mod common;

use std::fs;

#[test]
fn envoy_egress_allowlist_covers_circular_watchers_and_keeps_default_deny() {
    let root = common::workspace_root();
    let envoy = fs::read_to_string(root.join("infra/egress/envoy.yaml")).expect("envoy.yaml");

    for host in ["nsearchives.nseindia.com", "www.sebi.gov.in"] {
        assert!(
            envoy.contains(host),
            "infra/egress/envoy.yaml must allowlist circular watcher host {host}"
        );
    }
    assert!(
        envoy.contains("403") || envoy.contains("default_deny"),
        "infra/egress/envoy.yaml must keep default_deny 403 policy"
    );
}

#[test]
fn compose_files_mount_lakehouse_data_with_least_privilege() {
    let root = common::workspace_root();
    for file in ["compose.yaml", "compose.prod.yaml"] {
        let content = fs::read_to_string(root.join(file)).expect(file);
        assert!(
            content.contains("lakehouse_data"),
            "{file} must mount lakehouse_data volume"
        );
        assert!(
            content.contains("cap_drop") && content.contains("ALL"),
            "{file} must enforce cap_drop: ALL"
        );
        assert!(
            content.contains("no-new-privileges:true"),
            "{file} must enforce no-new-privileges:true"
        );
    }
}

#[test]
fn daily_tasks_route_has_no_unsafe_or_manual_order_entry() {
    let root = common::workspace_root();
    let src = fs::read_to_string(root.join("services/api-gateway/src/routes/daily_tasks.rs"))
        .expect("daily_tasks.rs");

    assert!(
        !src.contains("unsafe {") && !src.contains("unsafe fn "),
        "daily_tasks.rs must not contain unsafe blocks or functions"
    );
    assert!(
        !src.contains("Buy Call") && !src.contains("Sell Call") && !src.contains("Place Order"),
        "daily_tasks.rs must never introduce manual trading actions (ARCH-14)"
    );
    assert!(
        !src.contains("/orders/manual"),
        "daily_tasks.rs must never expose custom manual order routes (ARCH-14)"
    );
}
