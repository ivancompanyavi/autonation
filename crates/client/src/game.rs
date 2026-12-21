//! One play session: the sim, the player, the build tool and the open window. The adapter
//! hands in one `Input` per frame and draws what `Game` and `hud::hud` report. Every rule and
//! number comes from the sim; this only aims, turns input into actions and keeps time.

use autonation_sim::cash::{charges, price_of};
use autonation_sim::config::{ConnectionType, TICKS_PER_SECOND, building};
use autonation_sim::entities::size_of;
use autonation_sim::inspect::connection_tiers;
use autonation_sim::scenarios::{GarageLineOptions, garage_line, series_a_line};
use autonation_sim::{
    Action, ActionKind, CreateOptions, Dir, Entity, EntityType, Layer, LineType, MachineType, RemoveLayer, Sim, SimEvent,
};
use glam::{Vec2, Vec3};

use crate::models::{CELL, height, solid};
use crate::player::{Overhead, Player};
use crate::room;

/// Things a key or a button asks for (the adapter maps keys and clicks to these).
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// 0 is the empty hand (inspect), 1.. the hotbar
    Slot(usize),
    NextSlot,
    PrevSlot,
    Rotate,
    Upgrade,
    Automate,
    Rehire,
    ClearJam,
    Undo,
    ToggleResearch,
    /// close the open window
    Close,
    Pause,
    Faster,
    Slower,
    ToggleView,
    Save,
    Load,
    Start(Start),
    Buy(String),
    Pitch,
    Train,
    SkipTutorial,
    DismissTip(String),
}

/// How a game starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Start {
    /// a new campaign with the tutorial
    Tutorial(u32),
    /// everything buildable, empty map
    Sandbox(u32),
    /// the Series A sample line, people and AI together, in a sandbox
    SeriesA,
    /// the people-run Garage line, in a sandbox
    Garage,
}

impl Start {
    pub fn from_name(name: &str, seed: u32) -> Option<Start> {
        Some(match name {
            "tutorial" | "new" => Start::Tutorial(seed),
            "sandbox" | "empty" => Start::Sandbox(seed),
            "sample" | "series-a" => Start::SeriesA,
            "garage" => Start::Garage,
            _ => return None,
        })
    }

    pub fn sim(self) -> Sim {
        match self {
            Start::Tutorial(seed) => Sim::create(seed, CreateOptions { tutorial: true, campaign: true }),
            Start::Sandbox(seed) => Sim::create(seed, CreateOptions::default()),
            Start::SeriesA => series_a_line(42),
            Start::Garage => garage_line(&GarageLineOptions::default()),
        }
    }
}

/// One frame of input, already turned into game terms by the adapter.
#[derive(Clone, Debug, Default)]
pub struct Input {
    /// seconds since the last frame
    pub dt: f32,
    /// mouse movement in pixels
    pub mouse: Vec2,
    /// (strafe right, forward), -1..1
    pub wish: Vec2,
    pub sprint: bool,
    pub jump: bool,
    /// overhead view: turn left (+) or right (-)
    pub turn: f32,
    /// wheel steps, up positive
    pub wheel: f32,
    pub primary_held: bool,
    pub primary_pressed: bool,
    pub secondary_pressed: bool,
    /// the mouse is captured: looking around and building are on
    pub pointer_locked: bool,
    pub commands: Vec<Command>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    /// first person, on the factory floor (the game's view)
    Walk,
    /// above the factory (debug and screenshots)
    Overhead,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    /// upgrades, the pitch, the training run, and game options
    Research,
}

/// Where saves go: the browser's local storage, or a file natively.
pub trait Storage {
    fn read(&self) -> Option<String>;
    fn write(&mut self, json: &str) -> bool;
}

/// What the crosshair points at.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Target {
    /// the grid cell hit (a building's cell, or the ground)
    pub cell: Option<(i32, i32)>,
    /// the entity there: a building, else a belt, else a line
    pub entity: Option<u32>,
    /// with a building in hand: where its top-left cell would go
    pub anchor: Option<(i32, i32)>,
    /// with a building in hand: why it can't go there, if it can't
    pub blocked: Option<String>,
}

/// Seconds a notice stays on screen.
const NOTICE_SECONDS: f32 = 4.0;
/// Metres the build tool reaches on foot.
pub const REACH: f32 = 30.0;
const SPEEDS: [u32; 5] = [0, 1, 2, 4, 8];

pub struct Game {
    pub sim: Sim,
    pub view: View,
    pub player: Player,
    pub overhead: Overhead,
    /// the building, belt or line in hand; None is the empty hand
    pub hand: Option<EntityType>,
    /// direction of the next building (its output side)
    pub dir: Dir,
    pub target: Target,
    pub panel: Option<Panel>,
    /// game speed multiplier (0 = paused)
    pub speed: u32,
    /// the world stands still (screenshots)
    pub frozen: bool,
    /// recent sim events, oldest first
    pub log: Vec<SimEvent>,
    /// a short message from the client itself (saved, can't build here...)
    pub notice: Option<(String, f32)>,
    /// played by touch: the HUD names the on-screen buttons instead of keys
    pub touch: bool,
    acc: f32,
    /// last cell a held click built on, to lay runs
    painted: Option<(i32, i32)>,
    gesture: u32,
    /// the last cell the tool queued a piece on, and its direction
    last_laid: Option<((i32, i32), Dir)>,
    /// height of the solid thing on each cell, rebuilt each frame
    solid: Vec<Option<f32>>,
}

fn opening_view(sim: &Sim) -> (Player, Overhead) {
    let w = sim.state().width as f32 * CELL;
    let h = sim.state().height as f32 * CELL;
    // Stand south of what is built (or of the middle of an empty Garage), looking north at it.
    let floor = Vec2::new(room::COLS as f32, room::ROWS as f32) * CELL;
    let (lo, hi) = bounds_of(sim).unwrap_or((floor * 0.25, floor * 0.75));
    let centre = (lo + hi) / 2.0;
    // Everything stands in the Garage: so does the player. Else anywhere on the map will do.
    let end = if hi.x <= floor.x && hi.y <= floor.y { floor } else { Vec2::new(w, h) - 1.0 };
    let feet = Vec3::new(centre.x, 0.0, (hi.y + 3.0 * CELL).min(end.y));
    (Player::at(feet, 0.0, -0.25), Overhead::frame(lo, hi))
}

/// The rectangle (metres) holding everything built, if anything is.
pub fn bounds_of(sim: &Sim) -> Option<(Vec2, Vec2)> {
    let mut lo = Vec2::splat(f32::MAX);
    let mut hi = Vec2::splat(f32::MIN);
    for e in sim.state().entities.values() {
        let s = size_of(e.ty()) as f32;
        lo = lo.min(Vec2::new(e.x() as f32, e.y() as f32) * CELL);
        hi = hi.max(Vec2::new(e.x() as f32 + s, e.y() as f32 + s) * CELL);
    }
    (lo.x <= hi.x).then_some((lo, hi))
}

impl Game {
    pub fn new(start: Start) -> Game {
        Game::with_sim(start.sim())
    }

    pub fn with_sim(sim: Sim) -> Game {
        let (player, overhead) = opening_view(&sim);
        let mut g = Game {
            sim,
            view: View::Walk,
            player,
            overhead,
            hand: None,
            dir: 1,
            target: Target::default(),
            panel: None,
            speed: 1,
            frozen: false,
            log: Vec::new(),
            notice: None,
            touch: false,
            acc: 0.0,
            painted: None,
            gesture: 0,
            last_laid: None,
            solid: Vec::new(),
        };
        g.rebuild_solid();
        g
    }

    /// Start over with another game, keeping the view settings.
    fn replace(&mut self, sim: Sim, say: &str) {
        let view = self.view;
        let speed = self.speed.max(1);
        let touch = self.touch;
        *self = Game::with_sim(sim);
        self.touch = touch;
        self.view = view;
        self.speed = speed;
        self.say(say);
    }

    pub fn say(&mut self, text: impl Into<String>) {
        self.notice = Some((text.into(), NOTICE_SECONDS));
    }

    pub fn bounds(&self) -> Vec2 {
        Vec2::new(self.sim.state().width as f32, self.sim.state().height as f32) * CELL
    }

    /// The hotbar: the empty hand, then every type the player may build now.
    pub fn hotbar(&self) -> Vec<Option<EntityType>> {
        std::iter::once(None).chain(self.sim.buildable_types().into_iter().map(Some)).collect()
    }

    /// The hotbar slot of the hand.
    pub fn slot(&self) -> usize {
        self.hotbar().iter().position(|s| *s == self.hand).unwrap_or(0)
    }

    /// Fraction of the next tick already elapsed, for smooth item motion.
    pub fn alpha(&self) -> f32 {
        if self.frozen || self.speed == 0 { 0.0 } else { (self.acc * TICKS_PER_SECOND as f32).min(1.0) }
    }

    /// Height of the solid building on a cell, if one stands there.
    pub fn solid_at(&self, x: i32, y: i32) -> Option<f32> {
        let st = self.sim.state();
        if x < 0 || y < 0 || x >= st.width || y >= st.height {
            return None;
        }
        self.solid.get((y * st.width + x) as usize).copied().flatten()
    }

    fn rebuild_solid(&mut self) {
        let st = self.sim.state();
        let (w, h) = (st.width, st.height);
        let mut grid = vec![None; (w * h) as usize];
        for e in st.entities.values() {
            let ty = e.ty();
            if !solid(ty) {
                continue;
            }
            let s = size_of(ty);
            let top = height(ty);
            for y in e.y()..e.y() + s {
                for x in e.x()..e.x() + s {
                    if x >= 0 && y >= 0 && x < w && y < h {
                        grid[(y * w + x) as usize] = Some(top);
                    }
                }
            }
        }
        self.solid = grid;
    }

    /// Where the camera is and which way it looks.
    pub fn camera(&self) -> (Vec3, glam::Quat) {
        match self.view {
            View::Walk => (self.player.eye(), crate::player::rotation(self.player.yaw, self.player.pitch)),
            View::Overhead => (self.overhead.eye(), self.overhead.rotation()),
        }
    }

    /// Run one frame.
    pub fn frame(&mut self, input: &Input, storage: &mut dyn Storage) {
        if let Some((_, t)) = &mut self.notice {
            *t -= input.dt;
            if *t <= 0.0 {
                self.notice = None;
            }
        }
        for c in &input.commands {
            self.command(c.clone(), storage);
        }
        self.rebuild_solid();
        let free = self.panel.is_none() && !self.frozen;
        match self.view {
            View::Walk => {
                if free && input.pointer_locked {
                    self.player.look(input.mouse);
                    if input.wheel > 0.0 {
                        self.command(Command::PrevSlot, storage);
                    } else if input.wheel < 0.0 {
                        self.command(Command::NextSlot, storage);
                    }
                }
                let wish = if free && input.pointer_locked { input.wish } else { Vec2::ZERO };
                let jump = free && input.pointer_locked && input.jump;
                let bounds = (room::inner().0, self.bounds());
                let solid = |x, y| self.solid_at(x, y);
                let mut p = self.player;
                p.walk(input.dt, wish, input.sprint, jump, bounds, solid);
                self.player = p;
                self.aim();
                if free && input.pointer_locked {
                    self.act(input);
                } else {
                    self.painted = None;
                }
            }
            View::Overhead => {
                if free {
                    self.overhead.control(input.dt, input.wish, input.turn, input.wheel, self.bounds());
                }
                self.target = Target::default();
                self.painted = None;
            }
        }
        self.advance(input.dt);
    }

    /// Advance the sim by real time at the chosen speed.
    fn advance(&mut self, dt: f32) {
        if self.frozen {
            return;
        }
        if self.speed == 0 {
            if !self.sim.state().pending.is_empty() {
                let ev = self.sim.apply_pending();
                self.record(ev);
            }
            return;
        }
        let tick = 1.0 / TICKS_PER_SECOND as f32;
        // Never more than a quarter second of game time per frame: a slow frame slows the game
        // instead of freezing the page.
        self.acc += dt.min(0.25) * self.speed as f32;
        let mut ran = false;
        while self.acc >= tick {
            self.acc -= tick;
            let ev = self.sim.step();
            self.record(ev);
            ran = true;
        }
        if !ran && !self.sim.state().pending.is_empty() {
            let ev = self.sim.apply_pending();
            self.record(ev);
        }
    }

    fn record(&mut self, events: Vec<SimEvent>) {
        self.log.extend(events);
        if self.log.len() > 100 {
            let cut = self.log.len() - 100;
            self.log.drain(..cut);
        }
    }

    fn queue(&mut self, kind: ActionKind) {
        self.sim.queue(Action::new(kind));
    }

    fn command(&mut self, c: Command, storage: &mut dyn Storage) {
        let bar = self.hotbar();
        let cell = self.target.cell;
        match c {
            Command::Slot(i) => {
                if let Some(&s) = bar.get(i) {
                    self.hand = s;
                }
            }
            Command::NextSlot => self.hand = bar[(self.slot() + 1) % bar.len()],
            Command::PrevSlot => self.hand = bar[(self.slot() + bar.len() - 1) % bar.len()],
            Command::Rotate => match (self.hand, cell) {
                (None, Some((x, y))) => self.queue(ActionKind::Rotate { x, y }),
                _ => self.dir = (self.dir + 1) % 4,
            },
            Command::Upgrade => {
                if let Some((x, y)) = cell {
                    self.queue(ActionKind::Upgrade { x, y });
                }
            }
            Command::Automate => {
                if let Some((x, y)) = cell {
                    self.queue(ActionKind::Automate { x, y });
                }
            }
            Command::Rehire => {
                if let Some((x, y)) = cell {
                    self.queue(ActionKind::Rehire { x, y });
                }
            }
            Command::ClearJam => {
                if let Some((x, y)) = cell {
                    self.queue(ActionKind::ClearJam { x, y });
                }
            }
            Command::Undo => self.queue(ActionKind::Undo),
            Command::ToggleResearch => {
                self.panel = if self.panel.is_some() { None } else { Some(Panel::Research) };
            }
            Command::Close => self.panel = None,
            Command::Pause => self.speed = if self.speed == 0 { 1 } else { 0 },
            Command::Faster => {
                let i = SPEEDS.iter().position(|&s| s == self.speed).unwrap_or(1);
                self.speed = SPEEDS[(i + 1).min(SPEEDS.len() - 1)];
            }
            Command::Slower => {
                let i = SPEEDS.iter().position(|&s| s == self.speed).unwrap_or(1);
                self.speed = SPEEDS[i.saturating_sub(1)];
            }
            Command::ToggleView => {
                self.view = match self.view {
                    View::Walk => {
                        self.overhead.focus = Vec3::new(self.player.feet.x, 0.0, self.player.feet.z);
                        self.overhead.yaw = self.player.yaw;
                        View::Overhead
                    }
                    View::Overhead => {
                        let f = self.overhead.focus;
                        self.player = Player::at(Vec3::new(f.x, 0.0, f.z), self.overhead.yaw, -0.2);
                        View::Walk
                    }
                };
            }
            Command::Save => {
                let ok = storage.write(&self.sim.serialize());
                self.say(if ok { "Game saved." } else { "Could not save the game." });
            }
            Command::Load => match storage.read().map(|json| Sim::deserialize(&json)) {
                Some(Ok(sim)) => {
                    self.replace(sim, "Game loaded.");
                    self.panel = None;
                }
                Some(Err(e)) => self.say(format!("Could not load the save: {e}")),
                None => self.say("No saved game yet."),
            },
            Command::Start(start) => {
                let say = match start {
                    Start::Tutorial(_) => "New game. A garage and a dream.",
                    Start::Sandbox(_) => "Sandbox: everything is buildable and free.",
                    Start::SeriesA => "Loaded the Series A sample line in a sandbox.",
                    Start::Garage => "Loaded the Garage line in a sandbox.",
                };
                self.replace(start.sim(), say);
                self.panel = None;
            }
            Command::Buy(upgrade) => self.queue(ActionKind::Buy { upgrade }),
            Command::Pitch => self.queue(ActionKind::Pitch),
            Command::Train => self.train(),
            Command::SkipTutorial => self.queue(ActionKind::SkipTutorial),
            Command::DismissTip(tip) => self.queue(ActionKind::DismissTip { tip }),
        }
    }

    /// Start the next training run on a compute network: the one aimed at, else the first server's.
    fn train(&mut self) {
        let Some(research) = self.sim.available_research().into_iter().next() else {
            return self.say("No training run is open right now.");
        };
        let aimed = self.target.cell.filter(|&(x, y)| self.sim.compute_network_at(x, y).is_some());
        let server = || {
            self.sim
                .state()
                .entities
                .values()
                .find(|e| e.ty() == EntityType::Machine(MachineType::Server))
                .map(|e| (e.x(), e.y()))
        };
        match aimed.or_else(server) {
            Some((x, y)) => self.queue(ActionKind::StartTraining { research, x, y }),
            None => self.say("Training needs a server on a compute network."),
        }
    }

    /// The tier the build tool lays a belt or line at.
    pub fn lay_tier(&mut self, ty: EntityType) -> Option<usize> {
        ConnectionType::of(ty).map(|c| connection_tiers(self.sim.world(), c).lay)
    }

    /// $ the thing in hand costs, if this game charges.
    pub fn hand_price(&mut self) -> Option<f64> {
        let ty = self.hand?;
        if !charges(self.sim.state()) {
            return None;
        }
        let tier = self.lay_tier(ty).unwrap_or(0);
        Some(price_of(ty, tier))
    }

    /// March along the view ray: the first solid building, or the ground, is the target.
    fn aim(&mut self) {
        self.target = Target::default();
        let origin = self.player.eye();
        let dir = self.player.forward();
        let mut hit = None;
        let mut t = 0.0;
        while t < REACH {
            let p = origin + dir * t;
            let cell = ((p.x / CELL).floor() as i32, (p.z / CELL).floor() as i32);
            if self.solid_at(cell.0, cell.1).is_some_and(|h| p.y < h) {
                hit = Some((cell, true));
                break;
            }
            if p.y <= 0.0 {
                hit = Some((cell, false));
                break;
            }
            if room::hides(p) {
                return;
            }
            t += 0.05;
        }
        let Some((cell, on_building)) = hit else { return };
        let st = self.sim.state();
        if cell.0 < 0 || cell.1 < 0 || cell.0 >= st.width || cell.1 >= st.height {
            return;
        }
        self.target.cell = Some(cell);
        self.target.entity = [Layer::Building, Layer::PowerLine, Layer::ComputeLine]
            .into_iter()
            .find_map(|l| self.sim.entity_at(cell.0, cell.1, l).map(Entity::id));
        let Some(ty) = self.hand else { return };
        if on_building && !ty.is_line() {
            return;
        }
        let size = size_of(ty);
        // The aimed cell is the footprint's near edge, centred across the view: a big building
        // goes in front of the player rather than on top of them.
        let f = self.player.forward();
        let centred = |c: i32| c - (size - 1) / 2;
        let ahead = |c: i32, d: f32| if d >= 0.0 { c } else { c - (size - 1) };
        let anchor = if f.x.abs() > f.z.abs() { (ahead(cell.0, f.x), centred(cell.1)) } else { (centred(cell.0), ahead(cell.1, f.z)) };
        self.target.anchor = Some(anchor);
        self.target.blocked = self.why_not(ty, anchor);
    }

    /// Why `ty` can't be built at `anchor` right now, if it can't.
    fn why_not(&mut self, ty: EntityType, anchor: (i32, i32)) -> Option<String> {
        if let Err(reason) = self.sim.can_place(ty, anchor.0, anchor.1) {
            return Some(reason.to_string());
        }
        let size = size_of(ty);
        if let Some(wall) = room::why_not(ty, anchor.0, anchor.1, size) {
            return Some(wall.into());
        }
        if solid(ty)
            && self
                .player
                .body_cells()
                .iter()
                .any(|&(x, y)| x >= anchor.0 && x < anchor.0 + size && y >= anchor.1 && y < anchor.1 + size)
        {
            return Some("You are standing there".into());
        }
        if let Some(price) = self.hand_price() {
            if self.sim.state().company.cash < price {
                return Some("Not enough cash".into());
            }
        }
        None
    }

    fn place(&mut self, ty: EntityType, x: i32, y: i32, dir: Dir) {
        let model = ty.machine().filter(|&m| building(m).agent.is_some()).map(|_| self.sim.newest_model());
        let tier = self.lay_tier(ty).map(|t| t as i64);
        self.last_laid = Some(((x, y), dir));
        let kind = ActionKind::Place { ty, x, y, dir: Some(dir), model, tier };
        self.sim.queue(Action::grouped(kind, self.gesture as f64));
    }

    /// Left click builds (held, it lays a run of belts or lines); right click removes.
    fn act(&mut self, input: &Input) {
        if input.primary_pressed {
            self.gesture += 1;
        }
        if !input.primary_held {
            self.painted = None;
        }
        if input.secondary_pressed {
            if let Some((x, y)) = self.target.cell {
                let layer = match self.hand {
                    Some(EntityType::Line(LineType::PowerLine)) => Some(RemoveLayer::PowerLine),
                    Some(EntityType::Line(LineType::ComputeLine)) => Some(RemoveLayer::ComputeLine),
                    _ => None,
                };
                self.queue(ActionKind::Remove { x, y, layer });
            }
        }
        let Some(ty) = self.hand else { return };
        let Some(anchor) = self.target.anchor else { return };
        let run = ty == EntityType::Belt || ty.is_line();
        let dragged = input.primary_held && self.painted.is_some_and(|c| c != anchor);
        if dragged && run {
            // Walk from the last laid cell to this one a cell at a time, so a fast sweep still
            // lays an unbroken run; each piece points the way it was laid.
            let mut at = self.painted.unwrap();
            let mut guard = 0;
            while at != anchor && guard < 64 {
                guard += 1;
                let d: Dir = if at.0 != anchor.0 {
                    if anchor.0 > at.0 { 1 } else { 3 }
                } else if anchor.1 > at.1 {
                    2
                } else {
                    0
                };
                // The cell the run turns on points the new way too.
                if ty == EntityType::Belt {
                    let queued = self.last_laid.filter(|(c, _)| *c == at).map(|(_, d)| d);
                    let laid = queued.or_else(|| {
                        self.sim.entity_at(at.0, at.1, Layer::Building).filter(|e| e.ty() == EntityType::Belt).map(Entity::dir)
                    });
                    if let Some(cur) = laid.filter(|&cur| cur != d) {
                        for _ in 0..(d + 4 - cur) % 4 {
                            self.queue(ActionKind::Rotate { x: at.0, y: at.1 });
                        }
                    }
                }
                at = (at.0 + [0, 1, 0, -1][d as usize], at.1 + [-1, 0, 1, 0][d as usize]);
                self.dir = d;
                if self.sim.can_place(ty, at.0, at.1).is_ok() && room::why_not(ty, at.0, at.1, 1).is_none() {
                    self.place(ty, at.0, at.1, d);
                }
            }
        } else if input.primary_pressed && self.target.blocked.is_none() {
            self.place(ty, anchor.0, anchor.1, self.dir);
        } else if input.primary_pressed {
            if let Some(why) = self.target.blocked.clone() {
                self.say(why);
            }
        }
        if input.primary_held {
            self.painted = Some(anchor);
        }
    }
}
