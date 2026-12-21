//! Speed benchmark for the spec's performance target: 10,000 ticks with 200+ entities in under
//! 2 seconds. Reports the time and never fails on it: wall-clock limits flake on shared CI machines.
//! `cargo run --release -p autonation-sim --bin bench`. In GitHub Actions the result also goes to
//! the job summary.

use std::io::Write;
use std::time::Instant;

use autonation_sim::scenarios::big_factory;

const TICKS: u32 = 10_000;
const TARGET_MS: f64 = 2000.0;
const RUNS: usize = 3;

fn main() {
    let mut times = vec![];
    let mut entities = 0;
    for _ in 0..RUNS {
        let mut sim = big_factory(3, 5);
        entities = sim.state().entities.len();
        let start = Instant::now();
        sim.run(TICKS);
        times.push(start.elapsed().as_secs_f64() * 1000.0);
        assert!(sim.state().stats.shipped > 0, "the benchmark factory ships");
    }
    let best = times.iter().copied().fold(f64::INFINITY, f64::min);
    let ok = best < TARGET_MS;
    let runs: Vec<String> = times.iter().map(|t| format!("{t:.0}")).collect();
    let line = format!(
        "{} Sim benchmark (Rust): {TICKS} ticks, {entities} entities, best of {RUNS}: {best:.0} ms (target < {TARGET_MS} ms; runs {} ms)",
        if ok { "✅" } else { "⚠️" },
        runs.join(", ")
    );
    println!("{line}");
    if !ok {
        println!("::warning::{line}");
    }
    if let Ok(path) = std::env::var("GITHUB_STEP_SUMMARY") {
        if let Ok(mut f) = std::fs::OpenOptions::new().append(true).open(path) {
            let _ = writeln!(f, "{line}");
        }
    }
}
