//! Speed benchmark for the spec's performance target: 10,000 ticks with 200+ entities in under
//! 2 seconds. Reports the time and never fails on it: wall-clock limits flake on shared CI machines.
//! `cargo run --release -p autonation-sim --bin bench`. In GitHub Actions the result also goes to
//! the job summary.

use std::io::Write;
use std::time::Instant;

use autonation_sim::config::JOBS;
use autonation_sim::scenarios::{DOUBTED_TO_PHONES, big_factory, campus_company_actions, room_actions, trained_campus};
use autonation_sim::{ActionKind, Sim};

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
    let shop = shop_line();
    println!("{shop}");
    if !ok {
        println!("::warning::{line}");
    }
    if let Ok(path) = std::env::var("GITHUB_STEP_SUMMARY") {
        if let Ok(mut f) = std::fs::OpenOptions::new().append(true).open(path) {
            let _ = writeln!(f, "{line}\n\n{shop}");
        }
    }
}

/// What the finished back room of a shop adds to a tick of a whole company's campus: they are one world, and every
/// shop on Runway Row would add as much again.
fn shop_line() -> String {
    let campus = |shop: bool| {
        let mut sim = trained_campus(3, campus_company_actions());
        if shop {
            sim.queue(ActionKind::TakeJob { job: JOBS[0].id.into() });
            sim.step();
            for a in room_actions(JOBS[0].id, &DOUBTED_TO_PHONES, "1.0") {
                sim.queue(a);
            }
        }
        // until the lines are full
        sim.run(5_000);
        sim
    };
    // the two take turns, so that a busy machine is busy for both
    let mut sims = [campus(false), campus(true)];
    let mut best = [f64::INFINITY; 2];
    for _ in 0..2 * RUNS {
        for (sim, best) in sims.iter_mut().zip(&mut best) {
            *best = best.min(microseconds(sim));
        }
    }
    let [without, with] = best;
    let entities = |sim: &Sim| sim.state().entities.len();
    let (all, room) = (entities(&sims[0]), entities(&sims[1]) - entities(&sims[0]));
    format!("Sim benchmark, a finished back room ({room} entities) beside a campus of {all}: {without:.1} us a tick without it, {with:.1} us with it")
}

fn microseconds(sim: &mut Sim) -> f64 {
    let start = Instant::now();
    sim.run(TICKS / 4);
    start.elapsed().as_secs_f64() * 1e6 / (TICKS / 4) as f64
}
