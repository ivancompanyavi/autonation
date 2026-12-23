//! How long the game takes: a scripted player with human hands plays it from an empty Garage. It gets a
//! few actions a minute (walking, aiming and thinking included), buys only what the factory paid for, and
//! buys everything each round offers. The minutes it spends in each round are held to the targets of the
//! Design doc ("Phase 4"). `cargo test -p autonation-sim --test pacing -- --nocapture` prints the table.

use autonation_sim::cash::price_of;
use autonation_sim::config::{AREAS, JOBS, TICKS_PER_MINUTE, UPGRADES, UpgradeEffect, milestone};
use autonation_sim::inspect::{agents_in_reach, leaderboard_view, research_view};
use autonation_sim::jobs::{JobStage, job_view};
use autonation_sim::scenarios::{
    DOUBTED_TO_PHONES, GarageLineOptions, after_ipo_line_actions, campus_apps_actions, campus_company_actions, campus_platforms_actions, garage_line_actions, room_actions, seed_addition_actions,
};
use autonation_sim::types::RemoveLayer;
use autonation_sim::{Action, ActionKind, CreateOptions, EntityType, EventLevel, Layer, MachineType, Sim};

/// Things a first-time player places a minute. One machine, or one straight stretch of belt or line, is
/// one action: aiming, walking there and working out where it goes take longer than the click.
const ACTIONS_PER_MINUTE: u32 = 4;
const TICKS_PER_ACTION: u32 = TICKS_PER_MINUTE / ACTIONS_PER_MINUTE;

/// Minutes a first play should spend in each round (Design doc, "Phase 4"), in round order. The last one is
/// over when model 4.0 has its score on the benchmark.
const TARGETS: &[(&str, f64)] = &[("Garage", 30.0), ("Seed", 60.0), ("Series A", 90.0), ("Series B", 120.0), ("Series C", 150.0), ("IPO", 120.0)];
/// How far off a round may be, as a share of its target.
const TOLERANCE: f64 = 0.15;

struct Player {
    sim: Sim,
    round_start: u64,
    /// ticks spent placing and buying in this round; the rest is waiting for money or products
    busy: u64,
    rows: Vec<Row>,
}

struct Row {
    round: &'static str,
    minutes: f64,
}

/// Groups single cells into what a person does in one go: a straight stretch of one kind of belt or line.
fn strokes(actions: Vec<Action>) -> Vec<Vec<Action>> {
    let cell = |a: &Action| match &a.kind {
        ActionKind::Place { ty, x, y, .. } if !matches!(ty, EntityType::Machine(_)) => Some((*ty, *x, *y)),
        _ => None,
    };
    let mut out: Vec<Vec<Action>> = vec![];
    for a in actions {
        if let (Some(last), Some((ty, x, y))) = (out.last_mut(), cell(&a))
            && let (Some((t0, x0, y0)), Some((t1, x1, y1))) = (cell(&last[0]), cell(last.last().unwrap()))
            && t0 == ty
            && t1 == ty
            && (x - x1).abs() + (y - y1).abs() == 1
            && (x == x0 && x1 == x0 || y == y0 && y1 == y0)
        {
            last.push(a);
        } else {
            out.push(vec![a]);
        }
    }
    out
}

fn cost(actions: &[Action]) -> f64 {
    actions
        .iter()
        .map(|a| if let ActionKind::Place { ty, tier, .. } = &a.kind { price_of(*ty, tier.unwrap_or(0) as usize) } else { 0.0 })
        .sum()
}

impl Player {
    fn new(seed: u32) -> Player {
        let sim = Sim::create(seed, CreateOptions { tutorial: false, campaign: true, campus: true });
        Player { sim, round_start: 0, busy: 0, rows: vec![] }
    }

    fn cash(&self) -> f64 {
        self.sim.state().company.cash
    }

    /// One action, and the time it takes.
    fn act(&mut self, actions: Vec<Action>) {
        self.sim.run(TICKS_PER_ACTION);
        self.busy += TICKS_PER_ACTION as u64;
        let said = format!("{:?}", actions[0]);
        for a in actions {
            self.sim.queue(a);
        }
        let bad: Vec<_> = self.sim.apply_pending().into_iter().filter(|e| e.level == EventLevel::Warn).map(|e| e.text).collect();
        assert!(bad.is_empty(), "{said}: {bad:?}");
    }

    fn wait(&mut self, what: &str, done: impl Fn(&mut Sim) -> bool) {
        let from = self.sim.state().tick;
        while !done(&mut self.sim) {
            self.sim.step();
            let s = self.sim.state();
            assert!(s.tick - from < 6 * 60 * TICKS_PER_MINUTE as u64, "{what}: not after 6 hours, cash {}, {:?}", s.company.cash, s.stats.products);
        }
    }

    fn save_up(&mut self, what: &str, amount: f64) {
        self.wait(what, |s| s.state().company.cash >= amount);
    }

    fn build(&mut self, what: &str, actions: Vec<Action>) {
        self.save_up(what, cost(&actions));
        for stroke in strokes(actions) {
            self.act(stroke);
        }
    }

    fn buy(&mut self, upgrade: &str) {
        let price = research_view(self.sim.world()).upgrades.iter().find(|u| u.id == upgrade).unwrap_or_else(|| panic!("{upgrade} is for sale")).price;
        self.save_up(upgrade, price);
        self.act(vec![Action::new(ActionKind::Buy { upgrade: upgrade.into() })]);
    }

    /// Buys what is left of the round's shop, cheapest first.
    fn buy_the_rest(&mut self) {
        let round = self.sim.state().milestones_reached.len() as u32;
        let mut left: Vec<_> = UPGRADES
            .iter()
            .filter(|u| u.requires_milestone <= round && !self.sim.state().upgrades.iter().any(|o| o == u.id))
            .filter(|u| !matches!(u.effect, UpgradeEffect::Area { .. }))
            .collect();
        left.sort_by(|a, b| a.price.total_cmp(&b.price));
        for u in left {
            self.buy(u.id);
        }
    }

    fn train(&mut self, model: &str, (x, y): (i32, i32)) {
        let research = format!("train-{model}");
        self.save_up(model, autonation_sim::cash::research_price(&research));
        self.act(vec![Action::new(ActionKind::StartTraining { research, x, y })]);
    }

    /// Takes down everything in the area, one building or stretch at a time.
    fn clear(&mut self, area: &str) {
        let a = AREAS.iter().find(|a| a.id == area).unwrap();
        for (layer, there) in [
            (RemoveLayer::Building, Layer::Building),
            (RemoveLayer::PowerLine, Layer::PowerLine),
            (RemoveLayer::ComputeLine, Layer::ComputeLine),
        ] {
            let id_at = |s: &mut Sim, x: i32, y: i32| {
                let inside = (a.x..a.x + a.width).contains(&x) && (a.row()..a.row() + a.height).contains(&y);
                s.entity_at(x, y, there).filter(|_| inside).map(|e| (e.id(), e.as_machine().is_some()))
            };
            for y in a.row()..a.row() + a.height {
                for x in a.x..a.x + a.width {
                    let Some((_, machine)) = id_at(&mut self.sim, x, y) else { continue };
                    // the longer of the two straight stretches that start here
                    let mut stretch = |dx: i32, dy: i32| {
                        let sim = &mut self.sim;
                        let next = |n: &i32| id_at(sim, x + dx * n, y + dy * n).is_some_and(|(_, m)| !m);
                        1 + if machine { 0 } else { (1..).take_while(next).count() as i32 }
                    };
                    let (across, down) = (stretch(1, 0), stretch(0, 1));
                    let (n, dx, dy) = if across >= down { (across, 1, 0) } else { (down, 0, 1) };
                    self.act((0..n).map(|i| Action::new(ActionKind::Remove { x: x + dx * i, y: y + dy * i, layer: Some(layer) })).collect());
                }
            }
        }
    }

    fn close_round(&mut self, index: u32) {
        let m = milestone(index).unwrap();
        let into = |p: &Player| (p.sim.state().tick - p.round_start) as f64 / TICKS_PER_MINUTE as f64;
        let (mut product, mut cash) = (None, None);
        loop {
            let pitch = research_view(self.sim.world()).pitch.unwrap();
            if product.is_none() && pitch.product.is_none_or(|p| p.ready) {
                product = Some(into(self));
            }
            if cash.is_none() && self.cash() >= m.price {
                cash = Some(into(self));
            }
            if pitch.affordable {
                break;
            }
            self.sim.step();
            assert!(into(self) < 600.0, "{}: cash {}, {:?}", m.round, self.cash(), self.sim.state().stats.products);
        }
        self.act(vec![Action::new(ActionKind::Pitch)]);
        self.sim.step();
        assert_eq!(self.sim.state().milestones_reached.len(), index as usize);
        let round = if index == 1 { autonation_sim::config::STARTING_ROUND } else { milestone(index - 1).unwrap().round };
        let (minutes, building) = (into(self), self.busy as f64 / TICKS_PER_MINUTE as f64);
        self.done(round, minutes, building, product.unwrap(), cash.unwrap_or(f64::NAN));
    }

    fn done(&mut self, round: &'static str, minutes: f64, building: f64, product: f64, cash: f64) {
        println!(
            "{:<10} {:>6.0} min, {:>4.0} of them building; its products after {:>4.0}, its price after {:>4.0}",
            round, minutes, building, product, cash
        );
        self.rows.push(Row { round, minutes });
        self.round_start = self.sim.state().tick;
        self.busy = 0;
    }
}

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
    let mut p = Player::new(11);
    // Garage: people make features
    p.buy("mentoring");
    p.build("the Garage line", garage_line_actions(&GarageLineOptions::default()));
    p.buy_the_rest();
    p.close_round(1);

    // Seed: the office hall, for AI features
    p.buy("office-hall");
    p.build("the AI lab", seed_addition_actions());
    p.buy_the_rest();
    p.close_round(2);

    // Series A: the second floor, apps, and model 2.0
    p.buy("second-floor");
    p.build("the app line", campus_apps_actions());
    p.train("2.0", (53, 12));
    p.buy_the_rest();
    p.close_round(3);

    // Series B: the annex, and platforms
    p.buy("annex");
    p.build("the platform line", campus_platforms_actions());
    p.buy_the_rest();
    if with_the_job {
        do_the_job(&mut p);
    }
    p.close_round(4);

    // Series C: the data center, model 3.0, and the whole factory rebuilt around it
    p.buy("data-center");
    p.train("3.0", (53, 12));
    p.wait("model 3.0", |s| s.state().model_unlocked("3.0"));
    let line = campus_company_actions();
    p.save_up("the company line", cost(&line));
    for area in ["office-hall", "second-floor", "annex"] {
        p.clear(area);
    }
    p.build("the company line", line);
    // a manager for the first two coders, on the lines they already have
    p.build("the manager", vec![Action::place(MachineType::Manager, 32, 69, 1)]);
    assert_eq!(agents_in_reach(p.sim.world(), MachineType::Manager.into(), 32, 69), Some(2));
    p.buy_the_rest();
    p.close_round(5);

    // Public: the yard, model 4.0, and a line for it
    p.buy("campus-yard");
    p.buy_the_rest();
    p.train("4.0", (34, 44));
    p.wait("model 4.0", |s| s.state().model_unlocked("4.0"));
    let minutes = |p: &Player, tick: u64| (tick - p.round_start) as f64 / TICKS_PER_MINUTE as f64;
    let trained = minutes(&p, p.sim.state().tick);
    p.build("the line after the IPO", after_ipo_line_actions("4.0"));
    p.wait("a score", |s| leaderboard_view(s.world()).is_some_and(|v| v.bests.iter().any(|b| b.0 == "4.0")));
    let (all, building) = (minutes(&p, p.sim.state().tick), p.busy as f64 / TICKS_PER_MINUTE as f64);
    p.done("IPO", all, building, trained, f64::NAN);

    assert_eq!(p.rows.iter().map(|r| r.round).collect::<Vec<_>>(), TARGETS.iter().map(|t| t.0).collect::<Vec<_>>());
    for (row, (round, target)) in p.rows.iter().zip(TARGETS) {
        let off = (row.minutes - target) / target;
        assert!(off.abs() <= TOLERANCE, "{round}: {:.0} minutes, the target is {target}", row.minutes);
    }
}
