//! Spec target: 10,000 ticks with 200+ entities in under 2 s. Reports, never fails.
use std::time::Instant;

fn main() {
    let mut sim = spike_sim::Sim::scenario("stress", 1).unwrap();
    let n = sim.state().entities.len();
    let t = Instant::now();
    sim.run(10_000);
    let secs = t.elapsed().as_secs_f64();
    println!("10,000 ticks, {n} entities: {secs:.3} s (target < 2 s), shipped {}", sim.stats().shipped);
}
