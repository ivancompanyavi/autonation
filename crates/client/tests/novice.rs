//! A novice who only does what the objectives card says, one objective at a time. They have a sense of where
//! things fit (the floor plans of the sample lines) and know nothing else: a building goes up when the card
//! names it, a belt when the card says what should arrive where, a line when it asks for power or compute.
//! If the guidance leaves out something that the round needs, the novice gets stuck and so does this test.

use std::collections::{BTreeSet, HashMap};

use autonation_client::guidance::Mark;
use autonation_client::hud::hud;
use autonation_client::{Command, Game, Input, Start};
use autonation_client::saves::Memory;
use autonation_sim::cash::price_of;
use autonation_sim::config::{ObjectiveGoal, PortKind, TICKS_PER_MINUTE, building, milestone, research};
use autonation_sim::entities::work;
use autonation_sim::grid::{DX, DY, opposite};
use autonation_sim::inspect::machine_status;
use autonation_sim::objectives::objectives_view;
use autonation_sim::ports::ports_of;
use autonation_sim::scenarios::{GarageLineOptions, campus_apps_actions, garage_line_actions, seed_addition_actions};
use autonation_sim::{Action, ActionKind, Dir, Entity, EntityType, EventLevel, ItemKind, LineType, MachineType};

type Cell = (i32, i32);

/// Ticks between two things the novice does.
const PAUSE: u32 = 100;
/// Minutes on one objective before the novice gives up.
const PATIENCE: u64 = 150;

struct Novice {
    g: Game,
    /// what is still to be built of the round's floor plan
    plan: Vec<Action>,
}

/// The type, place and direction of something in the plan.
fn piece(a: &Action) -> Option<(EntityType, Cell, Dir)> {
    match &a.kind {
        ActionKind::Place { ty, x, y, dir, .. } => Some((*ty, (*x, *y), dir.unwrap_or(1))),
        _ => None,
    }
}

impl Novice {
    fn new() -> Novice {
        Novice { g: Game::new(Start::Tutorial(3)), plan: Vec::new() }
    }

    fn act(&mut self, what: &str, actions: Vec<Action>) {
        if actions.is_empty() {
            return;
        }
        let cost: f64 = actions.iter().filter_map(piece).map(|(ty, ..)| price_of(ty, 0)).sum();
        self.wait(what, |g| g.sim.state().company.cash >= cost);
        let text = format!("{:?}", actions[0]);
        for a in actions {
            self.g.sim.queue(a);
        }
        let bad: Vec<String> = self.g.sim.apply_pending().into_iter().filter(|e| e.level == EventLevel::Warn).map(|e| e.text).collect();
        assert!(bad.is_empty(), "{what}: {text}: {bad:?}");
        self.g.sim.run(PAUSE);
    }

    fn wait(&mut self, what: &str, done: impl Fn(&mut Game) -> bool) {
        let from = self.g.sim.state().tick;
        while !done(&mut self.g) {
            self.g.sim.step();
            let st = self.g.sim.state();
            if st.tick - from >= PATIENCE * TICKS_PER_MINUTE as u64 {
                let (cash, sold) = (st.company.cash, st.stats.products.clone());
                panic!("stuck at \"{what}\": cash {cash}, sold {sold:?}, stalled {:#?}", self.stalled());
            }
        }
    }

    /// For the message when the novice gets stuck.
    fn stalled(&mut self) -> Vec<String> {
        let all: Vec<(u32, MachineType, Cell)> = self.g.sim.state().entities.values().filter_map(|e| e.as_machine()).filter(|m| m.stall.is_some()).map(|m| (m.id, m.ty, (m.x, m.y))).collect();
        all.into_iter().map(|(id, ty, at)| format!("{ty:?} at {at:?}: {}", machine_status(self.g.sim.world(), id).unwrap().message)).collect()
    }

    /// Everything standing or planned, by the cell it is on: what, where its corner is, which way it faces, and
    /// whether it is only planned.
    fn floor(&self) -> HashMap<Cell, (EntityType, Cell, Dir, bool)> {
        let mut out = HashMap::new();
        let mut put = |ty: EntityType, (x, y): Cell, dir: Dir, planned: bool| {
            let size = ty.machine().map_or(1, |m| building(m).size);
            for cell in (0..size * size).map(|i| (x + i % size, y + i / size)) {
                // what stands wins, until it is taken down
                out.entry(cell).or_insert((ty, (x, y), dir, planned));
            }
        };
        for e in self.g.sim.state().entities.values() {
            match e {
                Entity::Machine(m) => put(m.ty.into(), (m.x, m.y), m.dir, false),
                Entity::Belt(b) => put(EntityType::Belt, (b.x, b.y), b.dir, false),
                Entity::Line(_) => {}
            }
        }
        for (ty, at, dir) in self.plan.iter().filter_map(piece).filter(|p| !matches!(p.0, EntityType::Line(_))) {
            put(ty, at, dir, true);
            if let Some(l) = ty.machine().and_then(|m| building(m).link.as_ref()) {
                let up = if at.1 >= 64 { -64 } else { 64 };
                put(l.other.into(), (at.0, at.1 + up), dir, true);
            }
        }
        out
    }

    /// The recipe that the plan has for the building at a corner.
    fn recipe_for(&self, at: Cell) -> Option<&str> {
        self.plan.iter().find_map(|a| match &a.kind {
            ActionKind::SetRecipe { x, y, recipe } if (*x, *y) == at => Some(recipe.as_str()),
            _ => None,
        })
    }

    /// What comes out of the buildings with a recipe other than their first, standing or planned.
    fn set_up(&self) -> HashMap<Cell, ItemKind> {
        let standing = self.g.sim.state().entities.values().filter_map(|e| e.as_machine()).filter(|m| m.recipe.is_some());
        let mut out: HashMap<_, _> = standing.filter_map(|m| Some(((m.x, m.y), work(m).output?))).collect();
        for (ty, at, _) in self.plan.iter().filter_map(piece) {
            let recipes = ty.machine().map_or(&[][..], |m| building(m).recipes);
            let set = self.recipe_for(at).and_then(|id| recipes.iter().find(|r| r.id == id)).and_then(|r| r.work.output);
            out.extend(set.map(|kind| (at, kind)));
        }
        out
    }

    /// The planned pieces on the way of `item` into the machine at `to`; None is any item.
    fn way_into(&self, to: Cell, item: Option<ItemKind>) -> BTreeSet<Cell> {
        let floor = self.floor();
        let (ty, at, dir, _) = floor[&to];
        let mut way = BTreeSet::new();
        for p in ports_of(ty.machine().unwrap(), at.0, at.1, dir).iter().filter(|p| p.kind == PortKind::In) {
            if floor.get(&(p.ox, p.oy)).is_some_and(|f| f.0 == EntityType::Belt && f.2 == opposite(p.side)) {
                let mut path = BTreeSet::new();
                if upstream(&floor, &self.set_up(), (p.ox, p.oy), item, &mut path) {
                    way.extend(path);
                }
            }
        }
        way.extend(self.leftovers(to, &way));
        way.into_iter().filter(|c| floor[c].3).collect()
    }

    /// What a splitter on the way sends to a trash, and what the machine at `to` rejects.
    fn leftovers(&self, to: Cell, way: &BTreeSet<Cell>) -> BTreeSet<Cell> {
        let floor = self.floor();
        let mut way = way.clone();
        let mut from: Vec<Cell> = way.iter().copied().chain([to]).collect();
        while let Some(cell) = from.pop() {
            let Some(&(EntityType::Machine(m), at, dir, _)) = floor.get(&cell) else { continue };
            let out = |k: PortKind| k == PortKind::Reject || building(m).routes && k == PortKind::Out;
            for p in ports_of(m, at.0, at.1, dir).iter().filter(|p| out(p.kind)) {
                let mut path = Vec::new();
                let mut at = (p.ox, p.oy);
                while let Some(&(EntityType::Belt, _, d, _)) = floor.get(&at) {
                    path.push(at);
                    at = (at.0 + DX[d as usize], at.1 + DY[d as usize]);
                    if path.len() > 200 {
                        break;
                    }
                }
                let end = floor.get(&at).and_then(|f| f.0.machine());
                if matches!(end, Some(MachineType::Trash | MachineType::Splitter)) && !way.contains(&at) {
                    path.push(at);
                    from.push(at);
                }
                if path.iter().any(|c| way.contains(c)) || end == Some(MachineType::Trash) || from.last() == Some(&at) {
                    way.extend(path);
                }
            }
        }
        way.into_iter().filter(|c| floor[c].3).collect()
    }

    /// Take from the plan what `which` picks.
    fn take(&mut self, which: impl Fn(EntityType, Cell) -> bool) -> Vec<Action> {
        let (mine, rest) = std::mem::take(&mut self.plan).into_iter().partition(|a| piece(a).is_some_and(|(ty, at, _)| which(ty, at)));
        self.plan = rest;
        mine
    }

    /// Buildings of the plan that the card calls for: "build an office", "it needs a coffee machine".
    /// One that the plan sets to another recipe waits until the card speaks of that recipe.
    fn build_named(&mut self, goal: Option<MachineType>, recipe: Option<&str>, words: &str) {
        let words = words.to_lowercase();
        let later: Vec<Cell> = self.plan.iter().filter_map(piece).map(|p| p.1).filter(|&at| self.recipe_for(at).is_some_and(|r| recipe != Some(r))).collect();
        let named = |m: MachineType| {
            let name = building(m).name.to_lowercase();
            Some(m) == goal || ["a", "an", "another", "two"].iter().any(|n| words.contains(&format!("{n} {name}")))
        };
        for a in self.take(|ty, at| ty.machine().is_some_and(named) && !later.contains(&at)) {
            let at = piece(&a).unwrap().1;
            self.act(&words, vec![a]);
            // the other end of a link can be turned
            let (turns, rest) = std::mem::take(&mut self.plan).into_iter().partition(|a| matches!(a.kind, ActionKind::Rotate { x, y } if x == at.0 && (y - at.1).abs() == 64));
            self.plan = rest;
            self.act(&words, turns);
        }
    }

    fn lay(&mut self, words: &str, way: BTreeSet<Cell>) {
        let calls_for = |m: MachineType| words.to_lowercase().contains(&building(m).name.to_lowercase());
        let pieces = self.take(|ty, at| way.contains(&at) && !matches!(ty, EntityType::Line(_)));
        for m in pieces.iter().filter_map(piece).filter_map(|p| p.0.machine()) {
            assert!(calls_for(m), "\"{words}\" takes {m:?}, which it doesn't mention");
        }
        self.act(words, pieces);
    }

    fn machines(&self, ty: MachineType) -> Vec<Cell> {
        self.g.sim.state().entities.values().filter_map(|e| e.as_machine()).filter(|m| m.ty == ty).map(|m| (m.x, m.y)).collect()
    }

    /// Reads the card and does what it says. Returns what it said.
    fn follow(&mut self) -> String {
        self.g.frame(&Input { dt: 0.3, commands: vec![Command::GotIt], ..Input::default() }, &mut Memory::default());
        let card = hud(&mut self.g, false).objectives.expect("there is always something to do");
        let now = card.lines.iter().find(|l| l.mark == Mark::Now).unwrap_or_else(|| panic!("nothing to do now: {card:?}")).text.clone();
        let words = format!("{now}. {}", card.how);
        let goal = objectives_view(self.g.sim.world()).unwrap().current().filter(|o| o.text == now).expect("the card is up to date").goal;
        let round = self.g.sim.state().milestones_reached.len();
        match goal {
            ObjectiveGoal::Own { upgrade } => self.buy(&words, ActionKind::Buy { upgrade: upgrade.into() }, autonation_sim::config::upgrade_def(upgrade).unwrap().price),
            ObjectiveGoal::Train { model } => {
                let id = format!("train-{model}");
                if self.g.sim.state().training.is_none() {
                    let (x, y) = self.machines(MachineType::Server)[0];
                    self.buy(&words, ActionKind::StartTraining { research: id.clone(), x, y }, research(&id).unwrap().price);
                }
            }
            ObjectiveGoal::Pitch => {
                let next = milestone(self.g.sim.state().milestones_reached.len() as u32 + 1).unwrap();
                self.buy(&words, ActionKind::Pitch, next.price);
                self.g.sim.step();
            }
            ObjectiveGoal::Stand { building: b, .. } | ObjectiveGoal::StandIn { building: b, .. } => {
                self.build_named(Some(b), None, &words);
                for at in self.machines(b).into_iter().filter(|_| !building(b).routes) {
                    if ["of its own", "Belt the", "lead one"].iter().any(|w| words.contains(w)) {
                        let way = self.way_into(at, None);
                        self.lay(&words, way);
                    }
                    if words.contains("reject port") {
                        let way = self.leftovers(at, &BTreeSet::new());
                        self.lay(&words, way);
                    }
                }
            }
            ObjectiveGoal::Run { building: b, recipe } => {
                self.build_named(Some(b), Some(recipe), &words);
                let (set, rest) = std::mem::take(&mut self.plan).into_iter().partition(|a| matches!(&a.kind, ActionKind::SetRecipe { recipe: r, .. } if r == recipe));
                self.plan = rest;
                self.act(&words, set);
            }
            ObjectiveGoal::Feed { item, to } => {
                self.build_named(None, None, &words);
                self.clear_the_way(&words);
                for at in self.machines(to) {
                    let way = self.way_into(at, Some(item));
                    self.lay(&words, way);
                }
            }
            ObjectiveGoal::Make { item, .. } => {
                self.build_named(None, None, &words);
                let named = MachineType::ALL.into_iter().filter(|m| words.to_lowercase().contains(&format!("the {}", building(*m).name.to_lowercase())));
                let set_up = self.set_up().into_iter().filter(|(_, makes)| *makes == item).map(|(at, _)| at);
                let standing: Vec<Cell> = self.g.sim.state().entities.values().filter_map(|e| e.as_machine()).map(|m| (m.x, m.y)).collect();
                for at in named.flat_map(|m| self.machines(m)).chain(set_up.filter(|at| standing.contains(at))).collect::<Vec<_>>() {
                    let way = self.way_into(at, None);
                    self.lay(&words, way);
                }
            }
            ObjectiveGoal::Power { .. } | ObjectiveGoal::PowerFor { .. } => self.wire(&words, LineType::PowerLine),
            ObjectiveGoal::Compute { .. } => self.wire(&words, LineType::ComputeLine),
            ObjectiveGoal::Ship | ObjectiveGoal::Score { .. } => {}
        }
        self.wait(&words, move |g| {
            g.sim.state().milestones_reached.len() > round || objectives_view(g.sim.world()).unwrap().all.iter().any(|o| o.done && o.goal == goal)
        });
        // an onboarding step ends a moment after its last objective
        self.wait(&words, |g| objectives_view(g.sim.world()).unwrap().current().is_some());
        now
    }

    fn buy(&mut self, words: &str, what: ActionKind, price: f64) {
        self.wait(words, |g| g.sim.state().company.cash >= price);
        self.act(words, vec![Action::new(what)]);
    }

    fn wire(&mut self, words: &str, line: LineType) {
        let lines = self.take(|ty, _| ty == EntityType::Line(line));
        self.act(words, lines);
    }

    /// "Take the belt away from the shipping dock": what the plan removes.
    fn clear_the_way(&mut self, words: &str) {
        if words.contains("Take the belt away") {
            let (gone, rest) = std::mem::take(&mut self.plan).into_iter().partition(|a| matches!(a.kind, ActionKind::Remove { .. }));
            self.plan = rest;
            self.act(words, gone);
        }
    }

    /// Plays until the round's pitch is bought.
    fn play_round(&mut self, plan: Vec<Action>) {
        self.plan = plan;
        let round = self.g.sim.state().milestones_reached.len();
        let from = self.g.sim.state().tick;
        while self.g.sim.state().milestones_reached.len() == round {
            let said = self.follow();
            println!("{:>5.1} min  {said}", (self.g.sim.state().tick - from) as f64 / TICKS_PER_MINUTE as f64);
        }
        let left: Vec<_> = self.plan.iter().filter_map(piece).collect();
        assert!(left.is_empty(), "the guidance never asked for {left:?}");
    }
}

/// Follow the belts back from `cell`. Collects what is on the way; true if it starts where `item` is made.
fn upstream(floor: &HashMap<Cell, (EntityType, Cell, Dir, bool)>, set_up: &HashMap<Cell, ItemKind>, cell: Cell, item: Option<ItemKind>, way: &mut BTreeSet<Cell>) -> bool {
    if way.contains(&cell) {
        return true;
    }
    let mut mine = BTreeSet::from([cell]);
    mine.extend(way.iter().copied());
    let mut found = false;
    for side in 0..4u8 {
        let next = (cell.0 + DX[side as usize], cell.1 + DY[side as usize]);
        let Some(&(ty, at, dir, _)) = floor.get(&next) else { continue };
        match ty {
            EntityType::Belt => found |= dir == opposite(side) && upstream(floor, set_up, next, item, &mut mine),
            EntityType::Machine(m) => {
                let Some(port) = ports_of(m, at.0, at.1, dir).into_iter().find(|p| (p.ox, p.oy) == cell && !matches!(p.kind, PortKind::In | PortKind::Power | PortKind::Compute)) else { continue };
                let entrance = building(m).link.as_ref().filter(|l| !l.entrance);
                if building(m).routes {
                    let (m, at, dir) = match entrance {
                        // the entrance is on the other floor
                        Some(l) => {
                            let there = floor[&(at.0, if at.1 >= 64 { at.1 - 64 } else { at.1 + 64 })];
                            (l.other, there.1, there.2)
                        }
                        None => (m, at, dir),
                    };
                    let mut through = mine.clone();
                    through.insert(at);
                    let ins: Vec<Cell> = ports_of(m, at.0, at.1, dir).iter().filter(|p| p.kind == PortKind::In).map(|p| (p.ox, p.oy)).collect();
                    let into = |c: &Cell| floor.get(c).is_some_and(|f| f.0 == EntityType::Belt && (c.0 + DX[f.2 as usize], c.1 + DY[f.2 as usize]) == at);
                    let mut any = false;
                    for c in ins.iter().filter(|c| into(c)) {
                        any |= upstream(floor, set_up, *c, item, &mut through);
                    }
                    if any {
                        mine = through;
                        found = true;
                    }
                } else {
                    let makes = match port.kind {
                        PortKind::Bug => Some(ItemKind::Bug),
                        PortKind::Reject | PortKind::Pass => Some(ItemKind::Code),
                        _ => set_up.get(&at).copied().or(building(m).output),
                    };
                    found |= item.is_none() || makes == item;
                }
            }
            EntityType::Line(_) => {}
        }
    }
    if found {
        way.extend(mine);
    }
    found
}

#[test]
fn a_novice_who_only_follows_the_guidance_closes_three_rounds() {
    let mut n = Novice::new();
    println!("The Garage");
    n.play_round(garage_line_actions(&GarageLineOptions::default()));
    println!("Seed");
    n.play_round(seed_addition_actions());
    println!("Series A");
    n.play_round(campus_apps_actions());
    assert_eq!(n.g.sim.state().milestones_reached, vec![1, 2, 3]);
    let hours = n.g.sim.state().tick as f64 / (60 * TICKS_PER_MINUTE) as f64;
    assert!(hours < 5.0, "it took {hours:.1} hours");
}
