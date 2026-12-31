#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `tf-p4-f4-t1`: Verify `m0018` C17 AutoFactory tables (`autofactory_config` singleton with
//! `autonomy_enabled DEFAULT false`, `autofactory_campaigns`, `autofactory_funnel_events`,
//! `autofactory_shadow_slots`) and clean `down()` order.

const M0018_SRC: &str = include_str!("../src/m0018_tf_c18_governance_and_c17_autofactory.rs");

#[test]
fn m0018_c17_autofactory_singleton_and_tables_verified() {
    let up_section = M0018_SRC.split("async fn down(").next().unwrap_or("");
    for required in [
        "CREATE TABLE IF NOT EXISTS autofactory_config",
        "singleton_id             SMALLINT PRIMARY KEY DEFAULT 1 CHECK (singleton_id = 1)",
        "autonomy_enabled         BOOLEAN NOT NULL DEFAULT false",
        "CHECK (max_trials_per_night BETWEEN 100 AND 100000)",
        "CHECK (max_gpu_hours BETWEEN 0.5 AND 18.0)",
        "CHECK (max_llm_usd_per_day BETWEEN 0.0 AND 50.0)",
        "CHECK (max_shadow_slots BETWEEN 2 AND 50)",
        "CREATE TABLE IF NOT EXISTS autofactory_campaigns",
        "CHECK (current_stage BETWEEN 1 AND 7)",
        "CREATE TABLE IF NOT EXISTS autofactory_funnel_events",
        "REFERENCES autofactory_campaigns(campaign_id)",
        "CREATE TABLE IF NOT EXISTS autofactory_shadow_slots",
        "trial_id              UUID NOT NULL UNIQUE",
        "CHECK (shadow_priority_score BETWEEN 0.0 AND 1.0)",
    ] {
        assert!(
            up_section.contains(required),
            "missing required m0018 C17 DDL fragment: {required}"
        );
    }

    let down_section = M0018_SRC.split("async fn down(").nth(1).unwrap_or("");
    let slots_pos = down_section
        .find("DROP TABLE IF EXISTS autofactory_shadow_slots;")
        .unwrap();
    let funnel_pos = down_section
        .find("DROP TABLE IF EXISTS autofactory_funnel_events;")
        .unwrap();
    let camp_pos = down_section
        .find("DROP TABLE IF EXISTS autofactory_campaigns;")
        .unwrap();
    let cfg_pos = down_section
        .find("DROP TABLE IF EXISTS autofactory_config;")
        .unwrap();
    assert!(slots_pos < camp_pos);
    assert!(funnel_pos < camp_pos);
    assert!(camp_pos < cfg_pos);
}
