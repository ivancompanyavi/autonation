//! Writes the config tables as JSON for the TypeScript package:
//! `cargo run -p autonation-sim --bin export-config > packages/sim/src/generated/config.json`.

fn main() {
    println!("{}", serde_json::to_string_pretty(&autonation_sim::export::config_export()).unwrap());
}
