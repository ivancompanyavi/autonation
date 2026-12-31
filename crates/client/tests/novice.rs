//! A novice who understands nothing by themselves: they ask Aurora for every single step, and do what she says. They
//! have a sense of where things fit (the floor plans of the sample lines) and know nothing else: a building goes up
//! when she names it, a belt when she says what should arrive where, a line when she asks for power or compute.
//! If she leaves out something that the round needs, the novice gets stuck and so does this test.

use std::collections::{BTreeSet, HashMap};

use autonation_client::errands;
use autonation_client::hud::hud;
use autonation_client::talk;
use autonation_client::{Command, Game, Input, Start};
use autonation_client::saves::Memory;
use autonation_sim::config::{LADDERS, Level, ObjectiveGoal, PortKind, TICKS_PER_MINUTE, building, milestone, research};
use autonation_sim::entities::work;
use autonation_sim::grid::{DX, DY, opposite};
use autonation_sim::inspect::{UpgradeStatus, machine_status, research_view};
use autonation_sim::objectives::objectives_view;
use autonation_sim::ports::ports_of;
use autonation_sim::playthrough::{automate_price, cost};
use autonation_sim::recipes::recipe_of;
use autonation_sim::scenarios::{
    GARAGE_LINE, GarageLineOptions, garage_demo_actions, garage_line_actions, garage_review_actions, garage_supply_actions, hall_corner_actions,
    research_line_actions, second_office_actions, seed_addition_actions,
};
use autonation_sim::{Action, ActionKind, Dir, Entity, EntityType, EventLevel, ItemKind, LineType, MachineType};

type Cell = (i32, i32);

/// Ticks between two things the novice does.
const PAUSE: u32 = 100;
/// Minutes on one objective before the novice gives up.
const PATIENCE: u64 = 150;
/// Ticks to walk to the far end of Runway Row, or back.
const WALK: u32 = 40 * 20;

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
        let up = |a: &Action| if let ActionKind::Automate { x, y } = a.kind { automate_price(self.next_step((x, y)).unwrap()) } else { 0.0 };
        let cost = cost(&actions) + actions.iter().map(up).sum::<f64>();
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

    /// Take from the plan what isn't a building, a belt or a line.
    fn pick(&mut self, which: impl Fn(&ActionKind) -> bool) -> Vec<Action> {
        let (mine, rest) = std::mem::take(&mut self.plan).into_iter().partition(|a| which(&a.kind));
        self.plan = rest;
        mine
    }

    /// What the building at a corner is automated into.
    fn next_step(&self, at: Cell) -> Option<MachineType> {
        let now = self.g.sim.state().entities.values().filter_map(|e| e.as_machine()).find(|m| (m.x, m.y) == at)?.ty;
        LADDERS.iter().find_map(|l| l.iter().skip_while(|s| s.ty != now).nth(1)).map(|s| s.ty)
    }

    /// Automate one building that the plan has for it, step by step.
    fn automate(&mut self, words: &str, into: MachineType) {
        let what = |n: &Novice, at: Cell| n.g.sim.state().entities.values().filter_map(|e| e.as_machine()).find(|m| (m.x, m.y) == at).map(|m| m.ty);
        let leads = |ty: MachineType| LADDERS.iter().any(|l| l.iter().skip_while(|s| s.ty != ty).skip(1).any(|s| s.ty == into));
        let next = self.plan.iter().find_map(|a| match a.kind {
            ActionKind::Automate { x, y } if what(self, (x, y)).is_some_and(leads) => Some((x, y)),
            _ => None,
        });
        let Some(at) = next else { return };
        let step = self.pick(|k| matches!(k, ActionKind::Automate { x, y } if (*x, *y) == at));
        while what(self, at) != Some(into) {
            self.act(words, step.clone());
        }
    }

    /// Buildings of the plan that she calls for: "build an office", "it needs a coffee machine".
    /// One that the plan sets to another recipe waits until she speaks of that recipe.
    fn build_named(&mut self, goal: Option<(MachineType, usize)>, recipe: Option<&str>, words: &str) {
        let words = words.to_lowercase();
        let later: Vec<Cell> = self.plan.iter().filter_map(piece).map(|p| p.1).filter(|&at| self.recipe_for(at).is_some_and(|r| recipe != Some(r))).collect();
        let named = |m: MachineType| {
            let name = building(m).name.to_lowercase();
            goal.is_some_and(|g| g.0 == m) || ["a", "an", "another", "two"].iter().any(|n| words.contains(&format!("{n} {name}")))
        };
        // of what the objective is about, as many as it asks for: the rest of them come up later
        let mut mine: Vec<Cell> = self.plan.iter().filter_map(piece).filter(|(ty, at, _)| ty.machine().is_some() && ty.machine() == goal.map(|g| g.0) && !later.contains(at)).map(|p| p.1).collect();
        let spare = mine.split_off(goal.map_or(0, |g| g.1).min(mine.len()));
        for a in self.take(|ty, at| ty.machine().is_some_and(named) && !later.contains(&at) && !spare.contains(&at)) {
            let (ty, at, _) = piece(&a).unwrap();
            // it goes into a belt that is there: "put this room in the code belt"
            let size = building(ty.machine().unwrap()).size;
            let gone = self.pick(|k| matches!(k, ActionKind::Remove { x, y, .. } if (at.0..at.0 + size).contains(x) && (at.1..at.1 + size).contains(y)));
            self.act(&words, gone);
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

    fn press(&mut self, c: Command) {
        self.g.frame(&Input { dt: 0.3, commands: vec![c], ..Input::default() }, &mut Memory::default());
    }

    /// Asks Aurora until she says exactly what to do, and does it. Returns what it was.
    fn follow(&mut self) -> String {
        self.press(Command::GotIt);
        assert!(hud(&mut self.g, false).objectives.is_some(), "there is always something to do");
        self.press(Command::AskAurora);
        let hint = hud(&mut self.g, false).note.expect("a hint").says;
        self.press(Command::AskAurora);
        let said = hud(&mut self.g, false).note.expect("an answer").says;
        let next = objectives_view(self.g.sim.world()).unwrap().current().expect("something comes next").clone();
        let (now, goal) = (next.text, next.goal);
        let words = format!("{now}. {}", next.how);
        let short = next.price.is_some_and(|p| self.g.sim.state().company.cash < p);
        assert!(said.to_lowercase().starts_with(&now.to_lowercase()), "she says it: {said}");
        // what is done in town she sends them to, and says who has it
        let way = errands::way(&self.g, goal);
        let all = way.as_ref().map_or(words.clone(), |way| format!("{now}. {way}"));
        assert!(short || said.eq_ignore_ascii_case(&all), "all of it: {said}");
        assert!(!hint.is_empty() && (short || matches!(goal, ObjectiveGoal::Ship | ObjectiveGoal::Sprint | ObjectiveGoal::Pitch) || !hint.eq_ignore_ascii_case(&said)), "a hint is not the answer: {hint}");
        let round = self.g.sim.state().milestones_reached.len();
        let sprint = |g: &mut Game| objectives_view(g.sim.world()).unwrap().sprint.map(|s| s.number);
        let at = sprint(&mut self.g);
        match goal {
            // for cash or for research points
            ObjectiveGoal::Own { upgrade } => {
                self.wait(&words, |g| research_view(g.sim.world()).upgrades.iter().any(|u| u.id == upgrade && u.status == UpgradeStatus::Available && u.affordable));
                self.act(&words, vec![Action::new(ActionKind::Buy { upgrade: upgrade.into() })]);
            }
            ObjectiveGoal::Train { model } => {
                let id = format!("train-{model}");
                if self.g.sim.state().training.is_none() {
                    let (x, y) = self.machines(MachineType::Server)[0];
                    self.buy(&words, ActionKind::StartTraining { research: id.clone(), x, y }, research(&id).unwrap().price);
                }
            }
            ObjectiveGoal::Pitch => {
                let next = milestone(self.g.sim.state().milestones_reached.len() as u32 + 1).unwrap();
                self.wait(&words, |g| g.sim.state().company.cash >= next.price);
                self.visit(errands::host(next.index as u8 - 1).id, "Pitch");
            }
            ObjectiveGoal::Stand { building: b, .. } | ObjectiveGoal::StandIn { building: b, .. } => {
                if words.contains("Automate") {
                    self.automate(&words, b);
                }
                let count = if let ObjectiveGoal::Stand { count, .. } = goal { count } else { usize::MAX };
                self.build_named(Some((b, count.saturating_sub(self.machines(b).len()))), None, &words);
                for line in LineType::ALL {
                    if words.contains("onnect") && words.contains(&format!("the {} line", if line == LineType::PowerLine { "power" } else { "compute" })) {
                        self.wire(&words, line);
                    }
                }
                for at in self.machines(b).into_iter().filter(|_| !building(b).routes) {
                    if ["of its own", "Belt the", "lead one"].iter().any(|w| words.contains(w)) {
                        let way = self.way_into(at, None);
                        self.lay(&words, way);
                    }
                }
            }
            ObjectiveGoal::Hire { building: b, recipe, .. } => {
                self.build_named(Some((b, usize::from(words.contains("a new")))), recipe, &words);
                if words.contains("belt it into") {
                    for at in self.machines(b).into_iter().chain(self.machines(MachineType::ProductStudio)) {
                        let way = self.way_into(at, None);
                        self.lay(&words, way);
                    }
                }
                let rooms: Vec<Cell> = self.g.sim.state().entities.values().filter_map(|e| e.as_machine()).filter(|m| m.ty == b && recipe.is_none_or(|r| recipe_of(m).is_some_and(|d| d.id == r))).map(|m| (m.x, m.y)).collect();
                let people = self.pick(|k| matches!(k, ActionKind::Hire { x, y, .. } if rooms.contains(&(*x, *y))));
                if way.is_some() {
                    self.wait(&words, |g| g.sim.state().company.cash >= Level::Junior.def().price);
                    self.visit("mr-hire", "Hire");
                } else {
                    self.act(&words, people);
                }
            }
            ObjectiveGoal::Run { building: b, recipe } => {
                self.build_named(Some((b, 1)), Some(recipe), &words);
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
            // one step up for each of them that the plan has
            ObjectiveGoal::Nobody { building: b } => {
                for into in self.machines(b).into_iter().filter_map(|at| self.next_step(at)).collect::<Vec<_>>() {
                    self.automate(&words, into);
                }
            }
            ObjectiveGoal::Ship | ObjectiveGoal::Sprint | ObjectiveGoal::Score { .. } => {}
        }
        self.wait(&words, move |g| {
            g.sim.state().milestones_reached.len() > round || sprint(g) != at || objectives_view(g.sim.world()).unwrap().all.iter().any(|o| o.done && o.goal == goal)
        });
        // an onboarding step ends a moment after its last objective
        self.wait(&words, |g| objectives_view(g.sim.world()).unwrap().current().is_some());
        now
    }

    /// Goes to see somebody in town, and agrees to what they have.
    fn visit(&mut self, who: &str, what: &str) {
        self.g.sim.run(WALK);
        let who = talk::givers().into_iter().find(|&w| talk::character(w).unwrap().id == who).expect("on the street");
        assert!(talk::meet(&mut self.g, who), "nothing to talk about");
        let agrees = |r: &&talk::Reply| matches!(r.1, talk::Then::Do(d, _) if format!("{d:?}") == what);
        let i = self.g.talking.as_ref().unwrap().replies().iter().position(agrees).unwrap_or_else(|| panic!("they don't talk about {what}"));
        self.press(Command::Answer(i));
        self.press(Command::Close);
        self.g.sim.run(WALK);
    }

    fn buy(&mut self, words: &str, what: ActionKind, price: f64) {
        self.wait(words, |g| g.sim.state().company.cash >= price);
        self.act(words, vec![Action::new(what)]);
    }

    fn wire(&mut self, words: &str, line: LineType) {
        let lines = self.take(|ty, _| ty == EntityType::Line(line));
        self.act(words, lines);
    }

    /// "Take the belt away from the shipping dock": the dock that the plan removes.
    fn clear_the_way(&mut self, words: &str) {
        if words.contains("Take the belt away") {
            let docks = self.machines(MachineType::ShipIt);
            let gone = self.pick(|k| matches!(k, ActionKind::Remove { x, y, .. } if docks.contains(&(*x, *y))));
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
        assert!(self.plan.is_empty(), "the guidance never asked for {:?}", self.plan);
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

/// The app line, out of what the Garage makes: a splitter behind the review room sends code through the gate to
/// the hall, where two more studios stand.
fn app_line() -> Vec<Action> {
    use MachineType as M;
    let place = |ty: EntityType, (x, y): Cell, dir: Dir| Action::new(ActionKind::Place { ty, x, y, dir: Some(dir), model: None, tier: None });
    let remove = |(x, y): Cell| Action::new(ActionKind::Remove { x, y, layer: None });
    let set = |(x, y): Cell, recipe: &str| Action::new(ActionKind::SetRecipe { x, y, recipe: recipe.into() });
    let (n, e, s, w) = (0, 1, 2, 3);
    // every leg goes from a cell to another in a straight line, not counting the second
    let belts = |legs: &[(Cell, Cell, Dir)]| -> Vec<Action> {
        let cells = |&(from, to, dir): &(Cell, Cell, Dir)| {
            let step = move |c: &Cell| Some((c.0 + DX[dir as usize], c.1 + DY[dir as usize]));
            std::iter::successors(Some(from), step).take_while(move |c| *c != to).map(move |c| (c, dir))
        };
        legs.iter().flat_map(cells).map(|(c, dir)| place(EntityType::Belt, c, dir)).collect()
    };
    let lines = |ty: LineType, runs: &[(Cell, Cell)]| -> Vec<Action> {
        runs.iter().flat_map(|&(a, b)| (a.0..=b.0).flat_map(move |x| (a.1..=b.1).map(move |y| (x, y)))).map(|c| place(ty.into(), c, e)).collect()
    };
    let dock = (34, 4);
    // the old studio makes room for the splitter
    let mut a = vec![remove((13, 3)), place(M::Splitter.into(), (13, 3), e)];
    a.extend(belts(&[((14, 3), (15, 3), e), ((13, 4), (13, 6), s), ((13, 6), (23, 6), e), ((23, 6), (23, 8), s), ((23, 8), (31, 8), e), ((31, 8), (31, 7), n)]));
    a.extend(belts(&[((31, 7), (35, 7), e), ((35, 7), (35, 13), s), ((35, 13), (36, 13), e)]));
    a.extend([place(M::ProductStudio.into(), (36, 13), e), set((36, 13), "integration"), place(M::DataMine.into(), (33, 14), e)]);
    a.extend(belts(&[((35, 14), (36, 14), e)]));
    a.extend(belts(&[((39, 14), (39, 11), n), ((39, 11), (36, 11), w), ((36, 11), (36, 6), n), ((36, 6), (38, 6), e)]));
    a.extend([remove(dock), place(M::ProductStudio.into(), (38, 4), e), set((38, 4), "app")]);
    a.extend(belts(&[(dock, (38, 4), e), ((41, 5), (43, 5), e)]));
    a.push(place(M::ShipIt.into(), (43, 5), e));
    a.extend([remove((16, 4)), remove((17, 4)), place(M::ProductStudio.into(), (15, 3), e)]);
    a.push(place(M::Server.into(), (34, 17), e));
    a.extend(lines(LineType::PowerLine, &[((33, 10), (39, 10)), ((39, 7), (39, 9)), ((34, 11), (34, 13)), ((33, 13), (33, 13)), ((35, 13), (35, 16)), ((36, 16), (37, 16)), ((28, 19), (34, 19))]));
    a.extend(lines(LineType::ComputeLine, &[((32, 18), (32, 19)), ((33, 19), (35, 19))]));
    a
}

fn automated(rooms: &[(i32, i32)]) -> Vec<Action> {
    rooms.iter().map(|&(x, y)| Action::new(ActionKind::Automate { x, y })).collect()
}

#[test]
fn a_novice_who_asks_for_everything_closes_three_rounds() {
    let mut n = Novice::new();
    println!("The Garage");
    n.play_round([garage_line_actions(&GarageLineOptions::default()), research_line_actions(Level::Junior), second_office_actions(Level::Junior)].concat());
    let offices = [GARAGE_LINE.office, GARAGE_LINE.second_office].map(|o| (o.x, o.y));
    println!("Seed");
    n.play_round([seed_addition_actions(), garage_supply_actions(), automated(&offices)].concat());
    println!("Series A");
    n.play_round([garage_review_actions(), automated(&offices), hall_corner_actions(), app_line(), garage_demo_actions()].concat());
    assert_eq!(n.g.sim.state().milestones_reached, vec![1, 2, 3]);
    let hours = n.g.sim.state().tick as f64 / (60 * TICKS_PER_MINUTE) as f64;
    assert!(hours < 5.0, "it took {hours:.1} hours");
}
