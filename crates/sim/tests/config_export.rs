//! The TypeScript package reads every config table from packages/sim/src/generated/config.json:
//! it must match the Rust config. Regenerate with
//! `cargo run -p autonation-sim --bin export-config > packages/sim/src/generated/config.json`.

#[test]
fn generated_config_json_is_up_to_date() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../packages/sim/src/generated/config.json");
    let file: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert!(
        file == autonation_sim::export::config_export(),
        "packages/sim/src/generated/config.json is out of date: run `cargo run -p autonation-sim --bin export-config > packages/sim/src/generated/config.json`"
    );
}
