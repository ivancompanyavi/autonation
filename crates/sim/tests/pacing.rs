//! How long the game takes: a scripted player with human hands plays it from an empty Garage. It gets a
//! few actions a minute (walking, aiming and thinking included), buys only what the factory paid for, and
//! buys everything each round offers. The minutes it spends in each round are held to the targets of the
//! Design doc ("Phase 4"). `cargo test -p autonation-sim --test pacing -- --nocapture` prints the table.

mod player;

use autonation_sim::config::{JOBS, TICKS_PER_MINUTE};
use autonation_sim::inspect::leaderboard_view;
use autonation_sim::jobs::{JobStage, job_view};
use autonation_sim::playthrough::{Step, rounds};
use autonation_sim::scenarios::{At, DOUBTED_TO_PHONES, after_ipo_line_actions, room_actions};
use autonation_sim::{Action, ActionKind};
use player::{Player, strokes};

/// Things a first-time player places a minute. One machine, or one straight stretch of belt or line, is
/// one action: aiming, walking there and working out where it goes take longer than the click.
const ACTIONS_PER_MINUTE: u32 = 4;
const TICKS_PER_ACTION: u32 = TICKS_PER_MINUTE / ACTIONS_PER_MINUTE;

/// Minutes a first play should spend in each round (Design doc, "Phase 4"), in round order. The last one is
/// over when model 4.0 has its score on the benchmark.
const TARGETS: &[(&str, f64)] = &[("Garage", 30.0), ("Seed", 60.0), ("Series A", 90.0), ("Series B", 120.0), ("Series C", 150.0), ("IPO", 120.0)];
/// How far off a round may be, as a share of its target.
const TOLERANCE: f64 = 0.15;

#[test]
fn every_round_takes_the_time_it_should() {
    play(false);
}

/// The shops are optional: whoever takes their jobs still plays rounds of the same length.
#[test]
fn a_job_in_town_does_not_hurry_the_rounds() {
    play(true);
}

/// The job of Hire & Sons from the handshake to the signature, while the campus earns by itself.
fn do_the_job(p: &mut Player) {
    let job = JOBS[0].id;
    let from = p.sim.state().tick;
    p.act(vec![Action::new(ActionKind::TakeJob { job: job.into() })]);
    for stroke in strokes(room_actions(job, &DOUBTED_TO_PHONES, "1.0")) {
        p.act(stroke);
    }
    p.wait("the shop's line", |s| job_view(s.world(), job).unwrap().stage == JobStage::Ready);
    p.act(vec![Action::new(ActionKind::HandOver { job: job.into() })]);
    p.sim.step();
    assert_eq!(job_view(p.sim.world(), job).unwrap().stage, JobStage::Done);
    println!("{:<10} {:>6.0} min", JOBS[0].shop, (p.sim.state().tick - from) as f64 / TICKS_PER_MINUTE as f64);
}

fn play(with_the_job: bool) {
    let mut p = Player::new(11, TICKS_PER_ACTION);
    let mut rows: Vec<f64> = vec![];
    for (round, steps) in rounds().into_iter().enumerate() {
        for step in steps {
            if matches!(step, Step::CloseRound(4)) && with_the_job {
                do_the_job(&mut p);
            }
            p.play(step);
        }
        rows.push(p.next_round(TARGETS[round].0));
    }

    // Public: the yard, model 4.0, and a line for it
    p.buy("campus-yard");
    p.buy_the_rest();
    p.play(Step::Train("4.0", At { x: 34, y: 44 }));
    p.wait("model 4.0", |s| s.state().model_unlocked("4.0"));
    p.build("the line after the IPO", after_ipo_line_actions("4.0"));
    p.wait("a score", |s| leaderboard_view(s.world()).is_some_and(|v| v.bests.iter().any(|b| b.0 == "4.0")));
    rows.push(p.next_round("IPO"));

    for (client, round, minutes) in &p.orders {
        println!("{client:<28} {} +{minutes:.0} min", TARGETS[*round].0);
    }
    assert_eq!(rows.len(), TARGETS.len());
    let off = |(minutes, (_, target)): &(&f64, &(&str, f64))| ((*minutes - target) / target).abs() > TOLERANCE;
    let bad: Vec<String> = rows.iter().zip(TARGETS).filter(off).map(|(m, (round, target))| format!("{round}: {m:.0} minutes, the target is {target}")).collect();
    assert!(bad.is_empty(), "{bad:?}");
}
