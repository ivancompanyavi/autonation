//! What the player hears: short cues for what just happened, a loop for every machine at work near the
//! player, and the room's own background. This decides which sound, where, how loud and how fast; the
//! adapter (`crates/game3d/src/audio.rs`) only plays it. The files are made by
//! `crates/game3d/sounds/build.py`.
//!
//! Cues come from what the sim did, not from what was asked for: a belt sounds when it is on the
//! floor, whoever put it there (a click, a held run, an undo).

use std::collections::{HashMap, HashSet};
use std::f32::consts::FRAC_1_SQRT_2;

use autonation_sim::entities::size_of;
use autonation_sim::inspect::{LiveState, StatusState, machine_status};
use autonation_sim::config::{Sink, building};
use autonation_sim::{ActionKind, Dir, Entity, EntityType, EventLevel, GameState, MachineEntity, MachineType, SimEvent, StallReason};
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

use crate::cinema;
use crate::game::{Game, View};
use crate::place::cell_size;
use crate::room;
use crate::scene::footprint_centre;

/// Something that happened and is heard once.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Cue {
    PlaceBuilding,
    PlaceBelt,
    PlaceCable,
    /// a click or a key that can't be done
    Invalid,
    Dismantle,
    /// a belt or a line taken away
    DismantleSmall,
    Rotate,
    /// something else in hand
    Pick,
    MenuOpen,
    MenuClose,
    /// a new model, a higher tier, a job automated
    Improve,
    ClearJam,
    /// an upgrade bought
    Buy,
    /// an area bought: its shutters go up
    Shutter,
    /// an objective done (`guidance` plays it)
    StepDone,
    ModelReady,
    Ship,
    /// a pitch bought: the funding round closes
    PitchClosed,
    /// a machine jammed
    Jam,
    Footstep,
    FootstepOutside,
    Jump,
    Land,
    /// the opening (`cinema`): an old phone's beep, somebody speaking on it, a thing put into a box, a laptop's lid, its
    /// mouse, all that Aurora says at first, what it says then, and the morning after
    Beep,
    Voicemail,
    BoxPacked,
    LidOpens,
    Click,
    Storm,
    Hello,
    Morning,
}

impl Cue {
    pub const ALL: [Cue; 31] = [
        Cue::PlaceBuilding,
        Cue::PlaceBelt,
        Cue::PlaceCable,
        Cue::Invalid,
        Cue::Dismantle,
        Cue::DismantleSmall,
        Cue::Rotate,
        Cue::Pick,
        Cue::MenuOpen,
        Cue::MenuClose,
        Cue::Improve,
        Cue::ClearJam,
        Cue::Buy,
        Cue::Shutter,
        Cue::StepDone,
        Cue::ModelReady,
        Cue::Ship,
        Cue::PitchClosed,
        Cue::Jam,
        Cue::Footstep,
        Cue::FootstepOutside,
        Cue::Jump,
        Cue::Land,
        Cue::Beep,
        Cue::Voicemail,
        Cue::BoxPacked,
        Cue::LidOpens,
        Cue::Click,
        Cue::Storm,
        Cue::Hello,
        Cue::Morning,
    ];

    pub fn def(self) -> CueDef {
        // files (one is picked each time), loudness, least seconds between two, how much the pitch varies
        let d = |files, gain, gap, vary| CueDef { files, gain, gap, vary };
        match self {
            Cue::PlaceBuilding => d(&["sounds/place_building.ogg"], 0.9, 0.08, 0.05),
            Cue::PlaceBelt => d(&["sounds/place_belt_1.ogg", "sounds/place_belt_2.ogg"], 0.6, 0.07, 0.06),
            Cue::PlaceCable => d(&["sounds/place_cable_1.ogg", "sounds/place_cable_2.ogg"], 0.5, 0.07, 0.08),
            Cue::Invalid => d(&["sounds/invalid.ogg"], 0.8, 0.15, 0.0),
            Cue::Dismantle => d(&["sounds/dismantle.ogg"], 0.8, 0.08, 0.05),
            Cue::DismantleSmall => d(&["sounds/dismantle_small.ogg"], 0.55, 0.07, 0.08),
            Cue::Rotate => d(&["sounds/rotate.ogg"], 0.5, 0.05, 0.04),
            Cue::Pick => d(&["sounds/pick.ogg"], 0.35, 0.04, 0.04),
            Cue::MenuOpen => d(&["sounds/menu_open.ogg"], 0.45, 0.05, 0.0),
            Cue::MenuClose => d(&["sounds/menu_close.ogg"], 0.4, 0.05, 0.0),
            Cue::Improve => d(&["sounds/improve.ogg"], 0.6, 0.1, 0.0),
            Cue::ClearJam => d(&["sounds/clear_jam.ogg"], 0.7, 0.1, 0.03),
            Cue::Buy => d(&["sounds/buy.ogg"], 0.65, 0.1, 0.0),
            Cue::Shutter => d(&["sounds/shutter.ogg"], 0.9, 1.0, 0.0),
            Cue::StepDone => d(&["sounds/step_done.ogg"], 0.5, 0.5, 0.0),
            Cue::ModelReady => d(&["sounds/model_ready.ogg"], 0.7, 1.0, 0.0),
            // at high game speed features ship in bursts: they must not pile up
            Cue::Ship => d(&["sounds/ship.ogg"], 0.6, 0.35, 0.02),
            Cue::PitchClosed => d(&["sounds/pitch_closed.ogg"], 0.85, 1.0, 0.0),
            Cue::Jam => d(&["sounds/jam.ogg"], 0.85, 2.0, 0.0),
            Cue::Footstep => d(
                &["sounds/step_1.ogg", "sounds/step_2.ogg", "sounds/step_3.ogg", "sounds/step_4.ogg"],
                0.45,
                0.12,
                0.08,
            ),
            Cue::FootstepOutside => d(
                &["sounds/step_out_1.ogg", "sounds/step_out_2.ogg", "sounds/step_out_3.ogg", "sounds/step_out_4.ogg"],
                0.45,
                0.12,
                0.08,
            ),
            Cue::Jump => d(&["sounds/jump.ogg"], 0.3, 0.1, 0.05),
            Cue::Land => d(&["sounds/land.ogg"], 0.45, 0.1, 0.05),
            Cue::Beep => d(&["sounds/opening_beep.ogg"], 0.4, 0.1, 0.0),
            Cue::Voicemail => d(&["sounds/opening_voice.ogg"], 0.5, 0.1, 0.0),
            Cue::BoxPacked => d(&["sounds/opening_box.ogg"], 0.6, 0.1, 0.0),
            Cue::LidOpens => d(&["sounds/opening_lid.ogg"], 0.5, 0.1, 0.0),
            Cue::Click => d(&["sounds/opening_click.ogg"], 0.5, 0.05, 0.03),
            Cue::Storm => d(&["sounds/opening_storm.ogg"], 0.6, 0.1, 0.0),
            Cue::Hello => d(&["sounds/opening_hello.ogg"], 0.6, 0.1, 0.0),
            Cue::Morning => d(&["sounds/opening_morning.ogg"], 0.6, 0.1, 0.0),
        }
    }
}

impl Cue {
    /// What is left of it however far away it happened. The player hears their own work anywhere the build
    /// tool reaches, and an alarm is worth a walk; a dock two halls away is only just there.
    fn carries(self) -> f32 {
        match self {
            Cue::Ship => 0.04,
            Cue::Jam => 0.25,
            _ => 0.5,
        }
    }
}

/// How a cue is played.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct CueDef {
    pub files: &'static [&'static str],
    pub gain: f32,
    /// seconds before the same cue may sound again
    pub gap: f32,
    /// the pitch differs by up to this fraction each time, so repeats don't sound like a machine gun
    pub vary: f32,
}

/// A cue to play now.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Played {
    pub cue: Cue,
    pub file: &'static str,
    /// where it comes from; None for the interface, the player's own body and news of the whole company
    pub at: Option<Vec3>,
    /// loudness where the player stands: a cue with a place is softer from afar
    pub gain: f32,
    pub speed: f32,
}

/// Volume and mute: the player's preference, kept apart from saved games.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Settings {
    /// all of it, 0..=10
    pub volume: u8,
    pub muted: bool,
    /// its parts, 0..=10 each: what is heard once, what goes on while machines work, and the air
    pub effects: u8,
    pub machines: u8,
    pub ambience: u8,
}

pub const MAX_VOLUME: u8 = 10;

impl Default for Settings {
    fn default() -> Self {
        Settings { volume: 8, muted: false, effects: MAX_VOLUME, machines: MAX_VOLUME, ambience: MAX_VOLUME }
    }
}

impl Settings {
    /// One step louder (+1) or softer (-1). Either way the sound comes back on.
    pub fn turn(&mut self, by: i8) {
        self.volume = self.volume.saturating_add_signed(by).min(MAX_VOLUME);
        self.muted = false;
    }

    pub fn words(&self) -> String {
        if self.muted { "Sound off".into() } else { format!("Volume {}%", self.volume as u32 * 100 / MAX_VOLUME as u32) }
    }

    /// What every sound is multiplied by.
    pub fn master(&self) -> f32 {
        if self.muted { 0.0 } else { loud(self.volume) }
    }
}

/// Ears hear ratios, so equal steps are squared.
fn loud(volume: u8) -> f32 {
    (volume as f32 / MAX_VOLUME as f32).powi(2)
}

/// The sound side of a `Game`: this frame's cues, and what it needs to remember between frames.
#[derive(Default)]
pub struct Sound {
    /// what to play this frame
    pub cues: Vec<Played>,
    /// where the player hears from this frame
    ears: Vec3,
    clock: f32,
    last: HashMap<Cue, f32>,
    /// the same for the docks, each on its own: a far one must not silence the one next to the player
    last_ship: HashMap<u32, f32>,
    /// machines already known to be jammed; None until the first look at a game, whose old jams are
    /// not news
    jammed: Option<HashSet<u32>>,
    /// metres walked since the last footstep
    stride: f32,
    rolls: u32,
}

impl Sound {
    pub(crate) fn begin_frame(&mut self, dt: f32, ears: Vec3) {
        self.ears = ears;
        self.clock += dt;
        self.cues.clear();
    }

    /// Another game starts: its jams are not news.
    pub(crate) fn forget_game(&mut self) {
        self.jammed = None;
        self.last_ship.clear();
    }

    /// Not the game's seeded dice: which footstep is heard must never change the simulation.
    fn roll(&mut self) -> f32 {
        self.rolls = self.rolls.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.rolls >> 8) as f32 / (1u32 << 24) as f32
    }

    pub(crate) fn play(&mut self, cue: Cue, at: Option<Vec3>) {
        match at {
            Some(centre) => self.play_from(cue, Spot { centre, half: 0.0 }),
            None if self.ready(cue) => self.sound_it(cue, None, 1.0),
            None => {}
        }
    }

    fn play_from(&mut self, cue: Cue, spot: Spot) {
        if self.ready(cue) {
            self.sound_it(cue, Some(spot.centre), self.from_here(cue, spot));
        }
    }

    /// Whether it is long enough since the last one; if so, this is the last one now.
    fn ready(&mut self, cue: Cue) -> bool {
        if self.last.get(&cue).is_some_and(|t| self.clock - t < cue.def().gap) {
            return false;
        }
        self.last.insert(cue, self.clock);
        true
    }

    /// What is left here of a cue from `spot`.
    fn from_here(&self, cue: Cue, spot: Spot) -> f32 {
        heard(spot.nearest(self.ears).distance(self.ears)).max(cue.carries())
    }

    /// A product left by the dock `id`.
    fn shipped(&mut self, id: u32, spot: Spot) {
        if self.last_ship.get(&id).is_some_and(|t| self.clock - t < Cue::Ship.def().gap) {
            return;
        }
        self.last_ship.insert(id, self.clock);
        self.sound_it(Cue::Ship, Some(spot.centre), self.from_here(Cue::Ship, spot));
    }

    fn sound_it(&mut self, cue: Cue, at: Option<Vec3>, left: f32) {
        let def = cue.def();
        let file = def.files[(self.roll() * def.files.len() as f32) as usize];
        let speed = 1.0 + (self.roll() * 2.0 - 1.0) * def.vary;
        self.cues.push(Played { cue, file, at, gain: def.gain * left, speed });
    }

    /// The player went from `from` to `to` (feet) this frame; `up`: were they in the air before, and after?
    pub(crate) fn walked(&mut self, from: Vec3, to: Vec3, up: (bool, bool), sprint: bool) {
        let (was_up, up) = (up.0, up.1);
        if up && !was_up {
            return self.play(Cue::Jump, None);
        }
        if was_up && !up {
            self.stride = 0.0;
            return self.play(Cue::Land, None);
        }
        let length = if sprint { SPRINT_STRIDE } else { STRIDE };
        let step = Vec2::new(to.x - from.x, to.z - from.z).length();
        if step < 1e-4 {
            // the first step after standing still comes soon
            self.stride = length * 0.7;
        } else if !up {
            self.stride += step;
            if self.stride >= length {
                self.stride %= length;
                let cue = if room::indoors(to) { Cue::Footstep } else { Cue::FootstepOutside };
                self.play(cue, None);
            }
        }
    }

    /// Compare the world before and after the sim moved on.
    pub(crate) fn compare(&mut self, before: &Marks, after: &GameState, events: &[SimEvent]) {
        let now = Marks::totals(after);
        if let Some(old) = &before.built {
            let new = built(after);
            let mut changed = false;
            for (id, b) in &new {
                let cue = match old.get(id) {
                    None => match b.ty {
                        EntityType::Belt => Cue::PlaceBelt,
                        EntityType::Line(_) => Cue::PlaceCable,
                        EntityType::Machine(_) => Cue::PlaceBuilding,
                    },
                    Some(was) if was.dir != b.dir => Cue::Rotate,
                    Some(was) if was != b => Cue::Improve,
                    Some(_) => continue,
                };
                changed = true;
                self.play_from(cue, b.spot);
            }
            for (_, b) in old.iter().filter(|(id, _)| !new.contains_key(id)) {
                changed = true;
                let cue = if matches!(b.ty, EntityType::Machine(_)) { Cue::Dismantle } else { Cue::DismantleSmall };
                self.play_from(cue, b.spot);
            }
            if now.training && !before.training {
                changed = true;
                self.play(Cue::Improve, None);
            }
            if !changed && events.iter().any(|e| e.level == EventLevel::Warn) {
                self.play(Cue::Invalid, None);
            } else if let Some((x, y)) = before.clearing {
                self.play_from(Cue::ClearJam, Spot::of(x, y, 1));
            }
        }
        if now.shipped > before.shipped {
            for (id, taken, spot) in docks(after) {
                if before.docks.get(&id).is_some_and(|was| taken > *was) {
                    self.shipped(id, spot);
                }
            }
        }
        for (cue, was, is) in [
            (Cue::PitchClosed, before.rounds, now.rounds),
            (Cue::ModelReady, before.models, now.models),
            (Cue::Buy, before.upgrades, now.upgrades),
        ] {
            if is > was {
                self.play(cue, None);
            }
        }
    }
}

/// Metres between footsteps.
const STRIDE: f32 = 2.4;
const SPRINT_STRIDE: f32 = 3.6;

/// Where a thing stands, and half its width: it is heard from its nearest side, not from its middle.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Spot {
    centre: Vec3,
    half: f32,
}

impl Spot {
    fn of(x: i32, y: i32, size: i32) -> Spot {
        Spot { centre: footprint_centre(x, y, size), half: size as f32 / 2.0 * cell_size(x, y) }
    }

    /// Its point nearest to `ears`, at the height machines are heard from.
    fn nearest(&self, ears: Vec3) -> Vec3 {
        let c = self.centre;
        Vec3::new(ears.x.clamp(c.x - self.half, c.x + self.half), c.y + SOURCE_HEIGHT, ears.z.clamp(c.z - self.half, c.z + self.half))
    }
}

/// Every dock that ships: how much it has taken in so far, and where it stands.
fn docks(st: &GameState) -> impl Iterator<Item = (u32, u64, Spot)> {
    st.entities.values().filter_map(|e| e.as_machine()).filter(|m| building(m.ty).sink == Some(Sink::Ship)).map(|m| {
        let taken = m.flow.as_ref().map_or(0, |f| f.inp.values().sum());
        (m.id, taken, Spot::of(m.x, m.y, size_of(m.ty.into())))
    })
}

/// One built thing, as far as sounds care.
#[derive(Clone, PartialEq, Debug)]
struct Built {
    ty: EntityType,
    dir: Dir,
    spot: Spot,
    tier: usize,
    model: Option<String>,
    staff: Vec<u32>,
}

fn built(st: &GameState) -> HashMap<u32, Built> {
    let of = |e: &Entity| {
        let (tier, model, staff) = match e {
            Entity::Machine(m) => (0, m.model.clone(), m.staff.iter().map(|s| s.id).collect()),
            Entity::Belt(b) => (b.tier, None, vec![]),
            Entity::Line(l) => (l.tier, None, vec![]),
        };
        Built { ty: e.ty(), dir: e.dir(), spot: Spot::of(e.x(), e.y(), size_of(e.ty())), tier, model, staff }
    };
    st.entities.values().map(|e| (e.id(), of(e))).collect()
}

/// The world before the sim moves on, to hear what changed.
pub(crate) struct Marks {
    /// what stands where; only looked at when the player asked for something
    built: Option<HashMap<u32, Built>>,
    /// the cell a jam is cleared at
    clearing: Option<(i32, i32)>,
    /// what each dock had taken in
    docks: HashMap<u32, u64>,
    training: bool,
    shipped: u64,
    rounds: u64,
    models: u64,
    upgrades: u64,
}

impl Marks {
    pub(crate) fn before(st: &GameState) -> Marks {
        let clearing = st.pending.iter().find_map(|a| match a.kind {
            ActionKind::ClearJam { x, y } => Some((x, y)),
            _ => None,
        });
        let docks = docks(st).map(|(id, taken, _)| (id, taken)).collect();
        Marks { built: (!st.pending.is_empty()).then(|| built(st)), clearing, docks, ..Marks::totals(st) }
    }

    fn totals(st: &GameState) -> Marks {
        Marks {
            built: None,
            clearing: None,
            docks: HashMap::new(),
            training: st.training.is_some(),
            shipped: st.stats.shipped,
            rounds: st.milestones_reached.len() as u64,
            models: st.unlocked_models.len() as u64,
            upgrades: st.upgrades.len() as u64,
        }
    }
}

/// Sound the alarm for machines that jammed since the last look.
pub(crate) fn hear_jams(g: &mut Game) {
    let now: HashSet<u32> = g
        .sim
        .state()
        .entities
        .values()
        .filter_map(|e| e.as_machine())
        .filter(|m| m.stall == Some(StallReason::Jammed))
        .map(|m| m.id)
        .collect();
    let Some(known) = g.sound.jammed.replace(now.clone()) else { return };
    let fresh: Vec<u32> = now.difference(&known).copied().collect();
    if fresh.is_empty() {
        return;
    }
    let ears = g.sound.ears;
    // several at once ring as one, from the nearest
    let away = |s: &Spot| s.nearest(ears).distance(ears);
    let spots = fresh.iter().filter_map(|id| g.sim.state().machine(*id)).map(|m| Spot::of(m.x, m.y, size_of(m.ty.into())));
    let nearest = spots.min_by(|a, b| away(a).total_cmp(&away(b)));
    if let Some(spot) = nearest {
        g.sound.play_from(Cue::Jam, spot);
    }
}

// ------------------------------------------------------------------ what goes on: machines and the room

/// What a looping sound belongs to. The adapter keeps one voice per source, and lets it follow `pos`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Source {
    Machine(u32),
    /// all the belts around the player, heard from the nearest one
    Belts,
}

/// How a machine sounds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hum {
    Working,
    /// short of power or compute: lower and slower
    Slow,
    /// stopped long enough to need the player
    Fault,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Loop {
    pub source: Source,
    pub state: Hum,
    pub file: &'static str,
    /// the side of it nearest to the player
    pub pos: Vec3,
    /// loudness where the player stands
    pub gain: f32,
    pub speed: f32,
}

/// A background sound around the player.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Bed {
    pub file: &'static str,
    pub gain: f32,
}

/// Everything that goes on sounding this frame.
#[derive(Clone, PartialEq, Debug)]
pub struct Mix {
    /// multiplies every sound; 0 when muted
    pub master: f32,
    /// and the cues by this too
    pub effects: f32,
    /// where the player hears from, and which way they face
    pub ears: Vec3,
    pub yaw: f32,
    pub loops: Vec<Loop>,
    pub beds: Vec<Bed>,
}

/// Metres from the side of a machine up to which it is at its loudest.
pub const NEAR: f32 = 2.5;
/// How fast it falls from there: real air has 1; more tells near from far in a hall full of machines.
const FALL: f32 = 1.6;
/// Metres at which nothing is left of it.
pub const FAR: f32 = 45.0;
/// Machines heard at a time: the loudest ones.
pub const VOICES: usize = 12;
/// Softer than this is not worth a voice.
const SILENT: f32 = 0.004;
/// What is left of a sound through a wall or a floor.
const THROUGH_WALL: f32 = 0.35;
/// Metres around the player in which belts count: more of them, more noise.
const BELTS_AROUND: f32 = 20.0;
/// Height above the floor machines are heard from.
const SOURCE_HEIGHT: f32 = 1.5;
/// How high above the factory the map view listens from.
const OVERHEAD_EARS: f32 = 6.0;

/// Game seconds a machine may stand still before it complains: time to wire up what was just built.
const PATIENCE: f64 = 6.0;

const FAULT: &str = "sounds/loop_fault.ogg";
const BELTS: &str = "sounds/loop_belt.ogg";
const ROOM: &str = "sounds/room.ogg";
const YARD: &str = "sounds/yard.ogg";
/// Three laptops and the town in the evening, for the opening.
const OLD_OFFICE: &str = "sounds/opening_office.ogg";
/// The air of the closed places: which areas share it, and how loud it is.
const AIRS: [(&str, &[&str], f32); 4] = [
    (ROOM, &["garage"], 0.21),
    ("sounds/office_air.ogg", &["office-hall", "second-floor", "agency"], 0.20),
    ("sounds/annex_air.ogg", &["annex"], 0.20),
    ("sounds/data_air.ogg", &["data-center"], 0.27),
];

/// Recipes that sound different from the first one of their building, by id.
const RECIPE_LOOPS: [(&str, (&str, f32)); 4] = [
    ("integration", ("sounds/loop_patch.ogg", 0.47)),
    ("app", ("sounds/loop_studio.ogg", 0.52)),
    ("platform", ("sounds/loop_platform.ogg", 0.58)),
    ("agentSuite", ("sounds/loop_weights.ogg", 0.61)),
];

/// The working sound of a machine: that of its recipe, or of its building.
fn working_loop(m: &MachineEntity) -> (&'static str, f32) {
    let of_recipe = m.recipe.as_deref().and_then(|r| RECIPE_LOOPS.iter().find(|(id, _)| *id == r));
    of_recipe.map_or_else(|| machine_loop(m.ty), |(_, l)| *l)
}

/// The working sound of a building, and how loud it is.
pub fn machine_loop(ty: MachineType) -> (&'static str, f32) {
    match ty {
        MachineType::CoalMine => ("sounds/loop_mine.ogg", 0.77),
        MachineType::Generator => ("sounds/loop_generator.ogg", 0.74),
        MachineType::DataMine => ("sounds/loop_datamine.ogg", 0.58),
        MachineType::Server => ("sounds/loop_server.ogg", 0.52),
        MachineType::Coder => ("sounds/loop_robot.ogg", 0.47),
        MachineType::Reviewer => ("sounds/loop_scanner.ogg", 0.52),
        MachineType::ProductStudio => ("sounds/loop_press.ogg", 0.74),
        MachineType::AiLab => ("sounds/loop_lab.ogg", 0.52),
        MachineType::EvalBench => ("sounds/loop_tests.ogg", 0.52),
        MachineType::Manager => ("sounds/loop_manager.ogg", 0.43),
        MachineType::Swarm => ("sounds/loop_swarm.ogg", 0.54),
        MachineType::TurbineHall => ("sounds/loop_turbine.ogg", 0.81),
        MachineType::GpuHall => ("sounds/loop_gpus.ogg", 0.65),
        MachineType::Boardroom => ("sounds/loop_board.ogg", 0.47),
        MachineType::ShipIt => ("sounds/loop_dock.ogg", 0.41),
        MachineType::Trash | MachineType::Shredder => ("sounds/loop_shredder.ogg", 0.36),
        MachineType::Reception | MachineType::ProductOwner | MachineType::DemoRoom => ("sounds/loop_people.ogg", 0.41),
        MachineType::Office | MachineType::SupportDesk => ("sounds/loop_office.ogg", 0.52),
        MachineType::CopilotDesk | MachineType::ProductAgent | MachineType::DesignAgent | MachineType::DemoAgent | MachineType::ResearchAgent | MachineType::SupportChatbot => ("sounds/loop_robot.ogg", 0.41),
        MachineType::Splitter | MachineType::Merger | MachineType::SmartSplitter => (BELTS, 0.22),
        MachineType::InTray | MachineType::CardWall | MachineType::OutTray | MachineType::SortingTray | MachineType::JoiningTray => (BELTS, 0.22),
        MachineType::MatchingDesk => ("sounds/loop_match.ogg", 0.36),
        MachineType::ScreeningBot => ("sounds/loop_screening.ogg", 0.36),
        MachineType::ReferencePhone => ("sounds/loop_references.ogg", 0.36),
        MachineType::PowerStrip | MachineType::Router => ("sounds/loop_riser.ogg", 0.14),
        MachineType::BeltLift | MachineType::BeltLiftExit | MachineType::BeltBridge | MachineType::BeltBridgeExit => ("sounds/loop_lift.ogg", 0.47),
        MachineType::PowerRiser | MachineType::ComputeRiser | MachineType::PowerTrunk | MachineType::ComputeTrunk => ("sounds/loop_riser.ogg", 0.36),
        MachineType::SeniorDesk | MachineType::LabelDesk | MachineType::DesignStudio | MachineType::WhiteboardRoom | MachineType::Lab => ("sounds/loop_desk.ogg", 0.41),
    }
}

/// Every sound file, for the adapter to load up front.
pub fn files() -> Vec<&'static str> {
    let mut all: Vec<&'static str> = Cue::ALL.iter().flat_map(|c| c.def().files).copied().collect();
    all.extend(MachineType::ALL.map(|t| machine_loop(t).0));
    all.extend(RECIPE_LOOPS.map(|(_, l)| l.0));
    all.extend([FAULT, BELTS, YARD, OLD_OFFICE]);
    all.extend(AIRS.map(|a| a.0));
    all.sort_unstable();
    all.dedup();
    all
}

/// How loud a sound of loudness 1 is from `distance` metres away.
pub fn heard(distance: f32) -> f32 {
    let left = ((FAR - distance) / (FAR - NEAR)).clamp(0.0, 1.0);
    (NEAR / distance.max(NEAR)).powf(FALL) * left.sqrt()
}

/// Where the player hears from: their head, or above the spot the map view looks at.
pub(crate) fn ears(g: &Game) -> (Vec3, f32) {
    if g.scene.is_some() {
        let (eye, turn) = g.camera();
        return (eye, turn.to_euler(glam::EulerRot::YXZ).0);
    }
    match g.view {
        View::Walk => (g.player.eye(), g.player.yaw),
        View::Overhead => (g.overhead.focus + Vec3::Y * OVERHEAD_EARS, g.overhead.yaw),
    }
}

/// What sounds on and on around the player now.
pub fn mix(g: &mut Game) -> Mix {
    let (ears, yaw) = ears(g);
    let place = room::room_at(ears);
    let still = g.frozen || g.speed == 0 || g.menu.is_some();
    let bed = |file, here: bool, near: f32, far: f32| Bed { file, gain: if here { near } else { far } * if still { 0.6 } else { 1.0 } };
    let here = place.map(|i| room::campus().rooms[i].area.id);
    let mut beds: Vec<Bed> = AIRS.iter().map(|(file, areas, gain)| bed(file, here.is_some_and(|h| areas.contains(&h)), *gain, 0.0)).collect();
    let old_office = cinema::evening(g).is_some();
    beds.push(bed(YARD, place.is_none() && !old_office, 0.28, if old_office { 0.0 } else { 0.03 }));
    beds.push(bed(OLD_OFFICE, old_office, 0.5, 0.0));
    let mut loops = if still { Vec::new() } else { loops(g, ears, place) };
    let set = &g.settings.sound;
    loops.iter_mut().for_each(|l| l.gain *= loud(set.machines));
    beds.iter_mut().for_each(|b| b.gain *= loud(set.ambience));
    Mix { master: set.master(), effects: loud(set.effects), ears, yaw, loops, beds }
}

fn loops(g: &mut Game, ears: Vec3, place: Option<usize>) -> Vec<Loop> {
    // at a higher game speed machines work audibly faster, but stay in tune with themselves
    let hurry = 1.0 + 0.07 * (g.speed as f32).log2();
    let wall = |pos: Vec3| if room::room_at(pos) == place { 1.0 } else { THROUGH_WALL };
    let mut near: Vec<(f32, Loop)> = Vec::new();
    let mut belts: Vec<Vec3> = Vec::new();
    let mut machines: Vec<(u32, (&str, f32), Vec3)> = Vec::new();
    for e in g.sim.state().entities.values() {
        let pos = Spot::of(e.x(), e.y(), size_of(e.ty())).nearest(ears);
        match e {
            Entity::Machine(m) if heard(pos.distance(ears)) > SILENT => machines.push((m.id, working_loop(m), pos)),
            Entity::Belt(_) if pos.distance(ears) < BELTS_AROUND => belts.push(pos),
            _ => {}
        }
    }
    for (id, (file, gain), pos) in machines {
        let Some(status) = machine_status(g.sim.world(), id) else { continue };
        let (state, file, gain, pace) = match status.state {
            StatusState::Live(LiveState::Working) => (Hum::Working, file, gain, hurry),
            StatusState::Live(LiveState::Slow) => (Hum::Slow, file, gain * 0.8, hurry * 0.8),
            StatusState::Stall(_) if status.alert && status.seconds >= PATIENCE => (Hum::Fault, FAULT, 0.7, 1.0),
            StatusState::Stall(_) => continue,
        };
        // two machines of a kind never run in step
        let own = 0.97 + 0.06 * ((id as f32 * FRAC_1_SQRT_2).fract());
        let gain = gain * wall(pos) * heard(pos.distance(ears));
        let l = Loop { source: Source::Machine(id), state, file, pos, gain, speed: pace * own };
        near.push((gain, l));
    }
    near.retain(|(loud, _)| *loud > SILENT);
    near.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut out: Vec<Loop> = near.into_iter().take(VOICES).map(|(_, l)| l).collect();
    if let Some(&pos) = belts.iter().min_by(|a, b| a.distance_squared(ears).total_cmp(&b.distance_squared(ears))) {
        let gain = 0.18 * (0.5 + belts.len() as f32 / 40.0).min(1.0) * wall(pos) * heard(pos.distance(ears));
        out.push(Loop { source: Source::Belts, state: Hum::Working, file: BELTS, pos: pos - Vec3::Y * (SOURCE_HEIGHT - 0.3), gain, speed: hurry });
    }
    out
}
