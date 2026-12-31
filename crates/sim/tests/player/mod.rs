//! Somebody who plays a whole game by the steps of `playthrough.rs`, and pays for everything with what the
//! factory earned. With human hands every action takes its time.
#![allow(dead_code)]

use autonation_sim::cash::research_price;
use autonation_sim::clients::{OrderStage, clients_view};
use autonation_sim::config::{AREAS, Level, ObjectiveGoal, SPRINTS, TICKS_PER_MINUTE, UPGRADES, UpgradeEffect, milestone};
use autonation_sim::inspect::{UpgradeStatus, machine_status, posts_view, research_view};
use autonation_sim::objectives::list_of;
use autonation_sim::playthrough::{Step, automate_price, cost};
use autonation_sim::scenarios::At;
use autonation_sim::sprints::of_round;
use autonation_sim::types::RemoveLayer;
use autonation_sim::{Action, ActionKind, CreateOptions, EntityType, EventLevel, Layer, Sim};

/// Hours a wait may take before the game counts as stuck.
const PATIENCE: u64 = 2;
/// Seconds that an errand in town takes, there and back at a walk and the talk included: to the shops, and to the
/// Accelerator at the far end of the street.
const TO_THE_STREET: u32 = 60;
const TO_THE_INVESTORS: u32 = 90;

pub struct Player {
    pub sim: Sim,
    /// ticks one action takes
    pub hands: u32,
    pub round_start: u64,
    /// ticks spent placing and buying in this round; the rest is waiting for money or products
    pub busy: u64,
    /// minutes into the round when each of its sprints was done
    pub sprints: Vec<(&'static str, f64)>,
    /// clients served: who, in which round, and the minutes into it
    pub orders: Vec<(&'static str, usize, f64)>,
    /// objectives that a sprint asked for and that nothing here ever did
    pub undone: Vec<String>,
    /// levels that Mr Hire has introduced
    met: Vec<Level>,
}

/// Groups single cells into what a person does in one go: a straight stretch of one kind of belt or line.
pub fn strokes(actions: Vec<Action>) -> Vec<Vec<Action>> {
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

impl Player {
    pub fn new(seed: u32, hands: u32) -> Player {
        let sim = Sim::create(seed, CreateOptions { tutorial: false, campaign: true, campus: true });
        Player { sim, hands, round_start: 0, busy: 0, sprints: vec![], orders: vec![], undone: vec![], met: vec![] }
    }

    pub fn cash(&self) -> f64 {
        self.sim.state().company.cash
    }

    /// Minutes since the round began.
    pub fn minutes(&self) -> f64 {
        (self.sim.state().tick - self.round_start) as f64 / TICKS_PER_MINUTE as f64
    }

    /// One action, and the time it takes.
    pub fn act(&mut self, actions: Vec<Action>) {
        self.sim.run(self.hands);
        self.busy += self.hands as u64;
        let said = format!("{:?}", actions[0]);
        for a in actions {
            self.sim.queue(a);
        }
        let bad: Vec<_> = self.sim.apply_pending().into_iter().filter(|e| e.level == EventLevel::Warn).map(|e| e.text).collect();
        assert!(bad.is_empty(), "{said}: {bad:?}");
    }

    /// To Runway Row and back, with a conversation in between: the campus works on meanwhile.
    fn errand(&mut self, seconds: u32) {
        let ticks = seconds * TICKS_PER_MINUTE / 60;
        self.sim.run(ticks);
        self.busy += ticks as u64;
    }

    /// What every machine that isn't at work says, for when the game is stuck.
    pub fn stuck(&mut self) -> String {
        let all: Vec<_> = self.sim.state().entities.values().filter_map(|e| e.as_machine().map(|m| (m.id, m.ty, m.x, m.y))).collect();
        let w = self.sim.world();
        let lines = all.into_iter().filter_map(|(id, ty, x, y)| {
            machine_status(w, id).filter(|s| s.state.key() != "working").map(|s| format!("{} {x},{y}: {}", ty.key(), s.message))
        });
        lines.collect::<Vec<_>>().join("\n")
    }

    fn lose_patience(&mut self, what: &str, from: u64) {
        let s = self.sim.state();
        if s.tick - from > PATIENCE * 60 * TICKS_PER_MINUTE as u64 {
            let (cash, products, work) = (s.company.cash, s.stats.products.clone(), s.stats.work.clone());
            panic!("{what}: not after {PATIENCE} hours, cash {cash}, {products:?}, {work:?}\n{}", self.stuck());
        }
    }

    pub fn wait(&mut self, what: &str, done: impl Fn(&mut Sim) -> bool) {
        let from = self.sim.state().tick;
        while !done(&mut self.sim) {
            self.sim.step();
            if self.sim.state().tick % 200 == 0 {
                self.study();
                self.serve();
            }
            self.lose_patience(what, from);
        }
    }

    pub fn save_up(&mut self, what: &str, amount: f64) {
        self.wait(what, |s| s.state().company.cash >= amount);
    }

    pub fn build(&mut self, what: &str, actions: Vec<Action>) {
        self.save_up(what, cost(&actions));
        for stroke in strokes(actions) {
            self.act(stroke);
        }
    }

    /// Spends research points as soon as there are enough for something.
    fn study(&mut self) {
        let next = research_view(self.sim.world()).upgrades.into_iter().filter(|u| u.points.is_some() && u.affordable).map(|u| u.id).next();
        if let Some(id) = next {
            self.sim.queue(ActionKind::Buy { upgrade: id.into() });
            self.sim.apply_pending();
        }
    }

    /// Takes every order there is, and learns the first thing a client offers.
    fn serve(&mut self) {
        for c in clients_view(self.sim.world()) {
            let client = c.id.to_string();
            match c.stage {
                OrderStage::Offered => {
                    self.errand(TO_THE_STREET);
                    self.sim.queue(ActionKind::TakeOrder { client });
                }
                OrderStage::Teaching => {
                    self.orders.push((c.name, self.sim.state().milestones_reached.len(), self.minutes()));
                    self.sim.queue(ActionKind::LearnRecipe { client, recipe: c.lessons[0].id.into() });
                }
                _ => {}
            }
        }
        self.sim.apply_pending();
    }

    pub fn buy(&mut self, upgrade: &str) {
        let price = research_view(self.sim.world()).upgrades.iter().find(|u| u.id == upgrade).unwrap_or_else(|| panic!("{upgrade} is for sale")).price;
        self.save_up(upgrade, price);
        self.act(vec![Action::new(ActionKind::Buy { upgrade: upgrade.into() })]);
    }

    /// Buys what is left of the round's shop, cheapest first.
    pub fn buy_the_rest(&mut self) {
        let mut left = research_view(self.sim.world()).upgrades;
        left.retain(|u| {
            let area = UPGRADES.iter().any(|d| d.id == u.id && matches!(d.effect, UpgradeEffect::Area { .. }));
            u.status == UpgradeStatus::Available && u.points.is_none() && !area
        });
        left.sort_by(|a, b| a.price.total_cmp(&b.price));
        for u in left {
            self.buy(u.id);
        }
    }

    fn id_at(&mut self, p: At) -> u32 {
        self.sim.entity_at(p.x, p.y, Layer::Building).unwrap_or_else(|| panic!("nothing at {p:?}")).id()
    }

    fn empty(&mut self, p: At) {
        let id = self.id_at(p);
        let staff = self.sim.state().machine(id).unwrap().staff.clone();
        if !staff.is_empty() {
            self.act(staff.iter().map(|s| Action::new(ActionKind::Relieve { worker: s.id })).collect());
        }
    }

    pub fn play(&mut self, step: Step) {
        let what: String = format!("{step:?}").chars().take(45).collect();
        let (from, cash) = (self.minutes(), self.cash());
        self.perform(step);
        println!("  {what:<46} {from:>4.0} -> {:>4.0} min, cash {:>6.2}M -> {:>6.2}M", self.minutes(), cash / 1e6, self.cash() / 1e6);
    }

    fn perform(&mut self, step: Step) {
        match step {
            Step::Buy(upgrade) => self.buy(upgrade),
            Step::Build(what, actions) => self.build(what, actions),
            Step::Post(p, level) => {
                let id = self.id_at(p);
                let waiting = posts_view(self.sim.world(), id).unwrap().bench.iter().find(|s| s.level == level).map(|s| s.id);
                if waiting.is_none() {
                    self.save_up("a new colleague", level.def().price);
                    // each level is met in person once
                    if !self.met.contains(&level) {
                        self.met.push(level);
                        self.errand(TO_THE_STREET);
                    }
                }
                self.empty(p);
                self.act(vec![Action::new(match waiting {
                    Some(worker) => ActionKind::Assign { x: p.x, y: p.y, worker },
                    None => ActionKind::Hire { x: p.x, y: p.y, level },
                })]);
            }
            Step::Automate(p, ty) => {
                self.save_up("a promotion of the machine", automate_price(ty));
                self.act(vec![Action::new(ActionKind::Automate { x: p.x, y: p.y })]);
                let id = self.id_at(p);
                assert_eq!(self.sim.state().machine(id).unwrap().ty, ty);
            }
            Step::Train(model, at) => {
                let research = format!("train-{model}");
                self.save_up(model, research_price(&research));
                self.act(vec![Action::new(ActionKind::StartTraining { research, x: at.x, y: at.y })]);
            }
            Step::Sprint(id) => self.finish(id),
            Step::Clear(area) => self.clear(area),
            Step::CloseRound(index) => self.close_round(index),
        }
    }

    /// Waits for a sprint, and notes which of its objectives have been met by then.
    fn finish(&mut self, id: &'static str) {
        let def = SPRINTS.iter().find(|s| s.id == id).unwrap();
        let at = of_round(def.round).position(|s| s.id == id).unwrap();
        let done = |s: &Sim| s.state().milestones_reached.len() > def.round || s.state().sprints.done.iter().any(|d| d == id);
        let mut left = list_of(self.sim.world(), def.round, at);
        let begun = self.sim.state().tick;
        while !done(&self.sim) {
            self.lose_patience(id, begun);
            let from = self.sim.state().tick;
            self.wait(id, |s| done(s) || s.state().tick >= from + 200);
            let now = list_of(self.sim.world(), def.round, at);
            left.retain(|o| !now.iter().any(|n| n.done && n.text == o.text));
        }
        let now = list_of(self.sim.world(), def.round, at);
        left.retain(|o| !now.iter().any(|n| n.done && n.text == o.text));
        self.undone.extend(left.into_iter().map(|o| format!("{id}: {}", o.text)));
        self.sprints.push((id, self.minutes()));
    }

    /// Takes down everything in the area, one building or stretch at a time.
    pub fn clear(&mut self, area: &str) {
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

    pub fn close_round(&mut self, index: u32) {
        self.buy_the_rest();
        let m = milestone(index).unwrap();
        self.wait(m.round, |s| research_view(s.world()).pitch.unwrap().affordable);
        let (round, sprints) = (index as usize - 1, of_round(index as usize - 1).count());
        let last = list_of(self.sim.world(), round, sprints).into_iter().filter(|o| !o.done && o.goal != ObjectiveGoal::Pitch);
        self.undone.extend(last.map(|o| format!("{}: {}", m.round, o.text)));
        self.errand(TO_THE_INVESTORS);
        self.act(vec![Action::new(ActionKind::Pitch)]);
        self.sim.step();
        assert_eq!(self.sim.state().milestones_reached, (1..=index).collect::<Vec<_>>());
    }

    /// The next round begins: says how the last one went, and how many minutes it took.
    pub fn next_round(&mut self, round: &str) -> f64 {
        let minutes = self.minutes();
        let sprints: Vec<String> = self.sprints.drain(..).map(|(id, at)| format!("{id} {at:.0}")).collect();
        let s = self.sim.state();
        println!(
            "{round:<10} {minutes:>5.0} min, {:>4.0} of them building; sprints: {}; {} studies, {:.0} points, {} stock options in all, cash {:.0}",
            self.busy as f64 / TICKS_PER_MINUTE as f64,
            sprints.join(", "),
            s.upgrades.iter().filter(|u| UPGRADES.iter().any(|d| d.id == *u && d.research.is_some())).count(),
            s.points,
            s.stock.earned,
            s.company.cash,
        );
        self.round_start = self.sim.state().tick;
        self.busy = 0;
        minutes
    }
}
