//! Which build this is: what a player reads out when something is wrong.

/// The version of the game (`Cargo.toml`), and in a build made by CI the commit it was made from:
/// "0.1.0 (1a2b3c4)".
pub fn version() -> String {
    describe(env!("CARGO_PKG_VERSION"), option_env!("AUTONATION_BUILD"))
}

fn describe(version: &str, build: Option<&str>) -> String {
    match build.map(str::trim).filter(|b| !b.is_empty()) {
        Some(build) => format!("{version} ({})", build.get(..7).unwrap_or(build)),
        None => version.to_string(),
    }
}

#[test]
fn a_build_of_ci_names_its_commit() {
    assert_eq!(describe("0.1.0", None), "0.1.0");
    assert_eq!(describe("0.1.0", Some("")), "0.1.0");
    assert_eq!(describe("0.1.0", Some("1a2b3c4d5e6f")), "0.1.0 (1a2b3c4)");
}
