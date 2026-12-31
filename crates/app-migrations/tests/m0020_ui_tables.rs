#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `tf-p4-f8-t1`: Verify `m0020` UI cockpit three-table migration (`ui_operator_preferences`,
//! `ui_push_subscriptions`, `ui_saved_views`), `ws_conflation_ms BETWEEN 50 AND 1000` check,
//! OpenBao-encrypted push auth secret (`BYTEA`), cascade FKs, and reverse drop order in `down()`.

const M0020_SRC: &str = include_str!("../src/m0020_tf_c20_chaos_ui_and_sql_roles.rs");

#[test]
fn m0020_ui_cockpit_three_tables_and_constraints_verified() {
    let up = M0020_SRC.split("async fn down(").next().unwrap_or("");
    for required in [
        "CREATE TABLE IF NOT EXISTS ui_operator_preferences",
        "default_mode           TEXT NOT NULL DEFAULT 'PAPER' CHECK (default_mode IN ('PAPER', 'LIVE'))",
        "ws_conflation_ms       INT NOT NULL DEFAULT 150 CHECK (ws_conflation_ms BETWEEN 50 AND 1000)",
        "p0_audio_siren_enabled BOOLEAN NOT NULL DEFAULT TRUE",
        "colorblind_palette     BOOLEAN NOT NULL DEFAULT FALSE",
        "pinned_underlyings     TEXT[] NOT NULL DEFAULT ARRAY['NIFTY', 'BANKNIFTY', 'FINNIFTY']",
        "CREATE TABLE IF NOT EXISTS ui_push_subscriptions",
        "operator_id     UUID NOT NULL REFERENCES ui_operator_preferences(operator_id) ON DELETE CASCADE",
        "auth_secret_enc BYTEA NOT NULL",
        "CREATE TABLE IF NOT EXISTS ui_saved_views",
        "UNIQUE (operator_id, route_path, view_name)",
    ] {
        assert!(
            up.contains(required),
            "missing required m0020 UI table DDL fragment: {required}"
        );
    }

    let down = M0020_SRC.split("async fn down(").nth(1).unwrap_or("");
    let saved_pos = down.find("DROP TABLE IF EXISTS ui_saved_views;").unwrap();
    let push_pos = down
        .find("DROP TABLE IF EXISTS ui_push_subscriptions;")
        .unwrap();
    let prefs_pos = down
        .find("DROP TABLE IF EXISTS ui_operator_preferences;")
        .unwrap();
    assert!(saved_pos < prefs_pos);
    assert!(push_pos < prefs_pos);
}
