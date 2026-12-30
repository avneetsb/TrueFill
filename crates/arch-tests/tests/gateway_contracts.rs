#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `ARCH-06`: HTTP `observe_router` and `--dump-openapi` contract check (`tf-p0-f3-t2`).

#[path = "common/mod.rs"]
mod common;

use std::fs;

#[test]
fn arch_06_gateway_uses_observe_router_and_dump_openapi() {
    let root = common::workspace_root();
    let gw_main = fs::read_to_string(root.join("services/api-gateway/src/main.rs")).unwrap();
    assert!(
        gw_main.contains("observe_router"),
        "ARCH-06: api-gateway must wrap routes with app_http::observe_router"
    );
    assert!(
        gw_main.contains("--dump-openapi"),
        "ARCH-06: api-gateway must support --dump-openapi"
    );

    let ml_main = fs::read_to_string(root.join("services/ml-service/src/main.rs")).unwrap();
    assert!(
        ml_main.contains("observe_router"),
        "ARCH-06: ml-service must wrap routes with app_http::observe_router"
    );

    let tf_spec = root.join("docs/openapi/truefill.v1.json");
    let contract_spec = root.join("contracts/openapi/api-gateway.json");
    if tf_spec.exists() && contract_spec.exists() {
        let a = fs::read(&tf_spec).unwrap();
        let b = fs::read(&contract_spec).unwrap();
        assert_eq!(
            a, b,
            "ARCH-06: docs/openapi/truefill.v1.json drifted from contracts/openapi/api-gateway.json"
        );
    }
}

#[test]
fn require_observe_router_and_dump_openapi() {
    arch_06_gateway_uses_observe_router_and_dump_openapi();
}
