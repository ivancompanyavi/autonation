//! One play session: the sim, the player, the build tool and the open window. The adapter
//! hands in one `Input` per frame and draws what `Game` and `hud::hud` report. Every rule and
//! number comes from the sim; this only aims, turns input into actions and keeps time.

use autonation_sim::areas::{area, area_at};
use autonation_sim::cash::{charges, money, price_of};
use autonation_sim::config::{AREAS, ConnectionType, Level, TICKS_PER_SECOND, Unit, building};
use autonation_sim::entities::size_of;
use autonation_sim::inspect::{agents_in_reach, connection_tiers, dismantle_view, placement_view, unlock_hint};
use autonation_sim::scenarios::{
    DOUBTED_TO_PHONES, GarageLineOptions, after_ipo_line, campus_apps_actions, campus_company_actions, campus_platforms_actions, garage_line_actions, halls_line_actions, junction_line_actions, moved,
    on_campus, room_actions, seed_addition_actions, series_a_line_actions, shop_asks, shop_job, trained_campus,
};
use autonation_sim::test_map::test_map;
use autonation_sim::{
    Action, ActionKind, CreateOptions, Dir, EntityType, ItemKind, Layer, LineType, RemoveLayer, Sim, SimEvent,
};
use glam::{Vec2, Vec3};

use crate::build_menu::menu_order;
use crate::cinema::{self, Scene};
use crate::crowd::{Crowd, Who};
use crate::errands::{self, Newcomer};
use crate::gear::{self, Copier, Copying, Gear};
use crate::frames::{FrameMeter, Load, Screen};
use crate::glossary::{self, Subject};
use crate::guidance::{self, Guide};
use crate::menu::{Act, Company, Menu, Page};
use crate::models::{CELL, height, solid};
use crate::player::{Overhead, Player};
use crate::place::{cell_at, cell_size, corner, floor_of, level_at};
use crate::room::{self, Deeds, When};
use crate::row::{self, BACK_ROOMS, BackRoom};
use crate::run::{self, Aim, Run};
use crate::saves::{Head, Storage, name_for};
use crate::settings::Settings;
use crate::shop;
use crate::sound::{self, Cue, Marks, Sound};
use crate::talk::{self, Talking};

/// Things a key or a button asks for (the adapter maps keys and clicks to these).
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// 0 is the empty hand (inspect), 1..=10 the hotbar. With the build menu open, puts the type
    /// under the pointer on that slot instead
    Slot(usize),
    /// take a type in hand, from the build menu
    Hold(EntityType),
    ToggleBuildMenu,
    /// build menu: the type under the pointer, whose card is shown
    Hover(EntityType),
    ToggleDismantle,
    /// talk to the person aimed at, or open the panel of the building there; or close that again
    Interact,
    /// in a conversation: say the reply with this number, counted from 0; the last one is goodbye
    Answer(usize),
    /// machine panel: dismantle the machine it shows
    DismantleOpen,
    /// something the founder carries
    Use(Gear),
    /// the laptop: open the panel of a building, wherever it is
    OpenMachine(u32),
    /// the company car: go to a stop, by its number
    Drive(usize),
    NextSlot,
    PrevSlot,
    Rotate,
    Upgrade,
    Automate,
    ClearJam,
    /// what the smart splitter sends to its filter port
    Filter(Option<ItemKind>),
    /// hire somebody of this level for the open building
    Hire(Level),
    /// put somebody who has no post to work in the open building
    Assign(u32),
    /// take somebody out of their post; they wait for another
    Relieve(u32),
    /// set the open building to another of its recipes, by id
    Recipe(&'static str),
    /// the model an agent runs
    Model(&'static str),
    Undo,
    ToggleResearch,
    ToggleClients,
    ToggleGlossary,
    /// open a page of the glossary
    Read(Subject),
    /// take the order of a client, by id
    TakeOrder(&'static str),
    /// learn a recipe from a client: whose, and which
    Learn(&'static str, &'static str),
    /// buy a piece of gear with stock options
    BuyGear(&'static str),
    /// close the open window; with none open, put away what is in hand; with an empty hand, pause
    Close,
    /// the pause menu
    OpenMenu,
    Menu(Act),
    Pause,
    Faster,
    Slower,
    /// show or hide the list of every key
    ToggleKeys,
    /// show or hide how fast the game draws
    ToggleFrames,
    ToggleView,
    /// the map: look at the other storey
    OtherStorey,
    /// save again where this game is kept, or choose where
    Save,
    /// choose what to load
    Load,
    Start(Start),
    Buy(String),
    Pitch,
    Train,
    SkipTutorial,
    DismissTip(String),
    /// put away the card on screen
    GotIt,
    /// what comes next: a hint, and asked again, the exact step
    AskAurora,
    /// keep the recipe of an item on screen, or take it off
    Pin(autonation_sim::ItemKind),
    /// on to the game: enough of the opening
    SkipScene,
    ToggleMute,
    Louder,
    Softer,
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
    /// the Garage line making AI features, as at Seed, in a sandbox
    Seed,
    /// the whole product chain, from features to platforms, in a sandbox
    Products,
    /// a factory with nobody in it that ends in a company, in a sandbox
    Company,
    /// the big buildings of the last rounds, in the campus yard, in a sandbox
    Halls,
    /// a public company on model 6.0, with nobody in it, in a sandbox
    AfterIpo,
    /// splitter, merger and smart splitter at work, in a sandbox
    Junctions,
    /// every building with every recipe, each at work on a stand of its own, in a company with everything open
    TestMap,
    /// at Series B, at the door of the employment agency, whose owner has a job
    AgencyAsks,
    /// at Series B, in the back room of the employment agency, with its job just taken
    Agency,
    /// the same, with a line that solves it
    AgencyLine,
}

impl Start {
    pub fn from_name(name: &str, seed: u32) -> Option<Start> {
        Some(match name {
            "tutorial" | "new" => Start::Tutorial(seed),
            "sandbox" | "empty" => Start::Sandbox(seed),
            "sample" | "series-a" => Start::SeriesA,
            "garage" => Start::Garage,
            "seed" => Start::Seed,
            "products" => Start::Products,
            "company" => Start::Company,
            "halls" => Start::Halls,
            "after-ipo" => Start::AfterIpo,
            "junctions" => Start::Junctions,
            "test-map" => Start::TestMap,
            "agency-asks" => Start::AgencyAsks,
            "agency" => Start::Agency,
            "agency-line" => Start::AgencyLine,
            _ => return None,
        })
    }

    /// The same start, dealt another hand where chance has a part in it.
    pub fn seeded(self, seed: u32) -> Start {
        match self {
            Start::Tutorial(_) => Start::Tutorial(seed),
            Start::Sandbox(_) => Start::Sandbox(seed),
            other => other,
        }
    }

    pub fn sim(self) -> Sim {
        match self {
            Start::Tutorial(seed) => Sim::create(seed, CreateOptions { tutorial: true, campaign: true, campus: true }),
            Start::Sandbox(seed) => on_campus(seed, vec![]),
            Start::SeriesA => on_campus(42, in_the_hall(series_a_line_actions())),
            Start::Garage => on_campus(42, garage_line_actions(&GarageLineOptions::default())),
            Start::Seed => on_campus(42, garage_line_actions(&GarageLineOptions::default()).into_iter().chain(seed_addition_actions()).collect()),
            Start::Products => on_campus(42, campus_line()),
            Start::Company => trained_campus(42, campus_company_actions()),
            Start::Halls => on_campus(42, halls_line_actions()),
            Start::AfterIpo => after_ipo_line(42, "6.0"),
            Start::Junctions => on_campus(42, in_the_hall(junction_line_actions())),
            Start::TestMap => {
                let mut sim = test_map(42);
                // it is all there to be looked at: nothing on it is news
                guidance::explain_all(sim.state_mut());
                sim
            }
            Start::AgencyAsks => shop_asks(42, "agency"),
            Start::Agency => shop_job(42, "agency"),
            Start::AgencyLine => {
                let mut sim = shop_job(42, "agency");
                for a in room_actions("agency", &DOUBTED_TO_PHONES, "1.0") {
                    sim.queue(a);
                }
                sim.step();
                sim
            }
        }
    }

    /// The shop whose back room it starts in.
    fn shop(self) -> Option<&'static BackRoom> {
        matches!(self, Start::Agency | Start::AgencyLine).then_some(&BACK_ROOMS[0]).filter(|_| row::OPEN)
    }
}

/// Where the sample lines that don't fit in the Garage stand: this far into the office hall.
pub const HALL_LINE: (i32, i32) = (3, 2);

fn in_the_hall(actions: Vec<Action>) -> Vec<Action> {
    let hall = area("office-hall").expect("the campus has an office hall");
    moved(actions, hall.x + HALL_LINE.0, hall.row() + HALL_LINE.1)
}

/// The company at Series C: the Garage's line, the people and the app line in the hall and over it, and the
/// platform line in the annex.
fn campus_line() -> Vec<Action> {
    let garage = garage_line_actions(&GarageLineOptions::default());
    garage.into_iter().chain(seed_addition_actions()).chain(campus_apps_actions()).chain(campus_platforms_actions()).collect()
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
    /// where the free pointer is on the screen, -1..1 to the right and up, and the screen's width over its height
    pub pointer: Option<(Vec2, f32)>,
    /// the screen's width over its height; 0 when nobody knows
    pub aspect: f32,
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
    /// orders, what clients teach, and the founder's gear
    Clients,
    /// what everything is for, where it is made and who needs it
    Glossary,
    /// everything that can be built, by category
    Build,
    /// one machine, by entity id
    Machine(u32),
    /// a conversation (`Game::talking`)
    Talk,
    /// the laptop's list of every building
    Laptop,
    /// where the company car can go
    Car,
}

/// What the crosshair points at.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Target {
    /// somebody near enough to talk to
    pub person: Option<Who>,
    /// the grid cell hit (a building's cell, or the ground)
    pub cell: Option<(i32, i32)>,
    /// the entity there: a building, else a belt, else a line
    pub entity: Option<u32>,
    /// with a building in hand: where its top-left cell would go
    pub anchor: Option<(i32, i32)>,
    /// with a building in hand: why it can't go there, if it can't
    pub blocked: Option<String>,
    /// with a building in hand: every cell it would cover, and whether that cell is free
    pub cells: Vec<((i32, i32), bool)>,
    /// with a manager in hand: how many agents it would have around it
    pub manages: Option<usize>,
    /// with a belt or line in hand: where a run would start or end
    pub aim: Option<Aim>,
    /// with a belt or line in hand: what a click would lay (before the first one: where it starts)
    pub run: Option<Run>,
    /// with the copy machine: what a click would do
    pub copying: Option<Copying>,
}

/// Slots on the hotbar, not counting the empty hand.
pub const HOTBAR_SLOTS: usize = 10;

/// Seconds the button is held before letting go counts as the end of a drag, not of a click.
const DRAG_SECONDS: f32 = 0.25;

/// Seconds a notice stays on screen.
const NOTICE_SECONDS: f32 = 4.0;
/// Seconds a remark of the narrator stays on screen.
const REMARK_SECONDS: f32 = 14.0;
/// Metres the build tool reaches on foot.
pub const REACH: f32 = 30.0;
/// No building is taller than this (metres).
const TALLEST: f32 = 15.0;
/// Seconds a shutter takes to go up.
const SHUTTER_SECONDS: f32 = 4.0;
const SPEEDS: [u32; 5] = [0, 1, 2, 4, 8];

pub struct Game {
    pub sim: Sim,
    pub view: View,
    pub player: Player,
    pub overhead: Overhead,
    /// the building, belt or line in hand; None is the empty hand
    pub hand: Option<EntityType>,
    /// dismantle mode: a click removes what the crosshair points at (the hand is empty then)
    pub dismantling: bool,
    /// the copy machine, while it is in use (the hand is empty then)
    pub copier: Option<Copier>,
    /// on the scooter
    pub riding: bool,
    /// the open machine panel was opened from the laptop, and closes to it
    from_laptop: bool,
    /// the hotbar's types; new types take the free slots, the build menu can reassign them
    bar: [Option<EntityType>; HOTBAR_SLOTS],
    /// types that already had their chance at a free slot
    bar_seen: Vec<EntityType>,
    /// build menu: the type whose card is shown
    pub hovered: Option<EntityType>,
    /// the page of the glossary that was read last
    pub reading: Option<Subject>,
    /// direction of the next building (its output side)
    pub dir: Dir,
    pub target: Target,
    pub panel: Option<Panel>,
    /// the title screen or the pause menu; the sim stands still behind it
    pub menu: Option<Menu>,
    /// the opening, while it plays; the sim stands still behind it
    pub scene: Option<Scene>,
    /// whose factory this is, and where it is saved
    pub company: Company,
    /// the player wants to leave the program
    pub quit: bool,
    /// a program of its own, not a page in a browser: it can be quit
    pub desktop: bool,
    /// game speed multiplier (0 = paused)
    pub speed: u32,
    /// the world stands still (screenshots)
    pub frozen: bool,
    /// recent sim events, oldest first
    pub log: Vec<SimEvent>,
    /// the narrator's latest remark, and how long it stays up
    pub said: Option<(SimEvent, f32)>,
    /// the list of every key is showing
    pub all_keys: bool,
    /// how fast the game draws, and whether that is on screen
    pub show_frames: bool,
    pub frames: FrameMeter,
    pub screen: Screen,
    /// what there is to draw, counted while the readout shows
    pub load: Load,
    /// a short message from the client itself (saved, can't build here...)
    pub notice: Option<(String, f32)>,
    /// played by touch: the HUD names the on-screen buttons instead of keys
    pub touch: bool,
    /// what helps the player along
    pub guide: Guide,
    /// where the people one can meet are, and who has stopped for the player
    pub crowd: Crowd,
    /// the conversation under way
    pub talking: Option<Talking>,
    /// owners of shops offer their jobs: only where their back rooms are
    pub back_rooms: bool,
    /// there is a town to run errands in (`errands`)
    pub in_town: bool,
    /// the first one hired, on the way to work
    pub newcomer: Option<Newcomer>,
    /// what is heard
    pub sound: Sound,
    /// what the player prefers, in every game
    pub settings: Settings,
    /// the sizes the player's screen can show, as the adapter found them
    pub resolutions: Vec<[u32; 2]>,
    /// what was owned a frame ago, and the shutters on their way up: whose, and for how many seconds
    owned: Deeds,
    opened: Vec<(&'static str, f32)>,
    acc: f32,
    /// where the run of belts or lines being laid starts, once chosen
    pub run_from: Option<Aim>,
    /// the button is still down since that start was chosen: for how many seconds
    dragging: Option<f32>,
    gesture: u32,
    /// dismantle mode: the layer to remove first where a cell holds several things
    layer: Option<Layer>,
    /// dismantle mode: the kind of belt or line a held click is sweeping up
    sweeping: Option<EntityType>,
    /// height of the solid thing on each cell, rebuilt each frame
    solid: Vec<Option<f32>>,
}

fn opening_view(sim: &Sim) -> (Player, Overhead) {
    // An empty Garage: at home, with the founders, the lounge and the sign.
    let Some((lo, hi)) = bounds_of(sim) else {
        let (feet, yaw, pitch) = room::WELCOME;
        let floor = corner(AREAS[0].width, AREAS[0].height);
        return (Player::at(feet, yaw, pitch), Overhead::frame(floor * 0.25, floor * 0.75));
    };
    // Stand south of what is built, looking north at it, on the floor of the same area.
    let centre = (lo + hi) / 2.0;
    let area = cell_at(hi - Vec3::new(1.0, 0.0, 1.0)).and_then(|(x, y)| area_at(x, y));
    let end = area.map_or(f32::MAX, |a| corner(a.x, a.row()).z + a.height as f32 * CELL - 1.0);
    let feet = Vec3::new(centre.x, lo.y, (hi.z + 3.0 * CELL).min(end));
    (Player::at(feet, 0.0, -0.25), Overhead::frame(lo, hi))
}

/// The rectangle on the floor (metres) holding everything built in the area with the most in it.
pub fn bounds_of(sim: &Sim) -> Option<(Vec3, Vec3)> {
    let mut areas: Vec<(Option<&str>, usize, Vec3, Vec3)> = Vec::new();
    for e in sim.state().entities.values() {
        let id = area_at(e.x(), e.y()).map(|a| a.id);
        let lo = corner(e.x(), e.y());
        let hi = lo + Vec3::new(1.0, 0.0, 1.0) * (size_of(e.ty()) as f32 * cell_size(e.x(), e.y()));
        match areas.iter_mut().find(|a| a.0 == id) {
            Some(a) => (a.1, a.2, a.3) = (a.1 + 1, a.2.min(lo), a.3.max(hi)),
            None => areas.push((id, 1, lo, hi)),
        }
    }
    areas.into_iter().max_by_key(|a| a.1).map(|(_, _, lo, hi)| (lo, hi))
}

/// Belts and lines are laid as runs, from a start to an end.
pub fn is_run(ty: EntityType) -> bool {
    ty.machine().is_none()
}

impl Game {
    pub fn new(start: Start) -> Game {
        let mut g = Game::with_sim(start.sim());
        if let Some(shop) = start.shop() {
            g.player = Player::at(shop.inside, std::f32::consts::PI, -0.3);
        }
        if start == Start::AgencyAsks && row::OPEN {
            g.player = Player::at(row::BEFORE_MR_HIRE, std::f32::consts::PI, -0.05);
        }
        if start == Start::TestMap {
            let (feet, yaw, pitch) = room::WELCOME;
            g.player = Player::at(feet, yaw, pitch);
        }
        // a company, but not the player's own one: it must not write over that
        g.company.ready_made = matches!(start, Start::TestMap | Start::AgencyAsks | Start::Agency | Start::AgencyLine);
        let seed = match start {
            Start::Tutorial(seed) | Start::Sandbox(seed) => seed,
            _ => 42,
        };
        g.company.name = name_for(seed).into();
        g.company.saved = g.sim.state().tick;
        g
    }

    pub fn with_sim(sim: Sim) -> Game {
        let (player, overhead) = opening_view(&sim);
        let mut g = Game {
            sim,
            view: View::Walk,
            player,
            overhead,
            hand: None,
            dismantling: false,
            copier: None,
            riding: false,
            from_laptop: false,
            bar: [None; HOTBAR_SLOTS],
            bar_seen: Vec::new(),
            hovered: None,
            reading: None,
            dir: 1,
            target: Target::default(),
            panel: None,
            menu: None,
            scene: None,
            company: Company::default(),
            quit: false,
            desktop: false,
            speed: 1,
            frozen: false,
            log: Vec::new(),
            said: None,
            all_keys: false,
            show_frames: false,
            frames: FrameMeter::default(),
            screen: Screen::default(),
            load: Load::default(),
            notice: None,
            touch: false,
            guide: Guide::default(),
            crowd: Crowd::default(),
            talking: None,
            back_rooms: row::OPEN,
            in_town: row::OPEN,
            newcomer: None,
            sound: Sound::default(),
            settings: Settings::default(),
            resolutions: Vec::new(),
            owned: Deeds::ALL,
            opened: Vec::new(),
            acc: 0.0,
            run_from: None,
            dragging: None,
            gesture: 0,
            layer: None,
            sweeping: None,
            solid: Vec::new(),
        };
        g.fill_bar();
        g.rebuild_solid();
        g
    }

    /// Go on with another game, keeping what belongs to the player and not to the company.
    pub(crate) fn replace(&mut self, mut next: Game, say: Option<String>) {
        next.touch = self.touch;
        next.desktop = self.desktop;
        next.sound = std::mem::take(&mut self.sound);
        next.sound.forget_game();
        next.settings = std::mem::take(&mut self.settings);
        next.resolutions = std::mem::take(&mut self.resolutions);
        (next.show_frames, next.screen) = (self.show_frames, std::mem::take(&mut self.screen));
        next.speed = self.speed.max(1);
        *self = next;
        if let Some(text) = say {
            self.say(text);
        }
    }

    /// Start a game from the beginning.
    pub(crate) fn start(&mut self, start: Start) {
        let say = match start {
            Start::Tutorial(_) => "New game. A garage and a dream.",
            Start::Sandbox(_) => "Sandbox: everything is buildable and free.",
            Start::SeriesA => "Loaded the Series A sample line in a sandbox.",
            Start::Garage => "Loaded the Garage line in a sandbox.",
            Start::Halls => "Loaded the halls line in a sandbox: it stands in the campus yard.",
            Start::AfterIpo => "Loaded a public company on model 6.0 in a sandbox: it stands in the campus yard.",
            Start::Junctions => "Loaded the belt junctions in a sandbox.",
            Start::Seed => "Loaded the Seed line, with its AI lab, in a sandbox.",
            Start::Products => "Loaded the product line, features to platforms, over the hall, the second floor and the annex. A sandbox.",
            Start::TestMap => "Loaded the test map: every building and every recipe, at work. The laptop lists where each one is.",
            Start::AgencyAsks => "Loaded a company at Series B with nothing built. Mr Hire has a job for it.",
            Start::Agency => "Loaded the job at Hire & Sons, just taken: you are in their back room.",
            Start::AgencyLine => "Loaded the job at Hire & Sons with a line that solves it.",
            Start::Company => "Loaded the company line, from data to a company with nobody in it, over four areas. A sandbox.",
        };
        self.replace(Game::new(start), None);
        if let Start::Tutorial(_) = start {
            self.open_with_the_opening(say.into());
        } else {
            self.say(say);
        }
    }

    /// Stand where the player stood when the game was saved, with the hotbar they had.
    pub(crate) fn restore(&mut self, head: &Head) {
        if let Some(p) = head.player() {
            self.player = p;
        }
        let saved = head.hotbar();
        if saved.iter().any(Option::is_some) {
            let buildable = self.sim.buildable_types();
            self.bar = std::array::from_fn(|i| saved.get(i).copied().flatten().filter(|ty| buildable.contains(ty)));
            self.bar_seen = self.bar.into_iter().flatten().collect();
            self.fill_bar();
        }
    }

    /// A window or a menu is open, or the opening plays: the pointer is free, and the player stands still.
    pub fn covered(&self) -> bool {
        self.panel.is_some() || self.menu.is_some() || self.scene.is_some()
    }

    pub fn say(&mut self, text: impl Into<String>) {
        self.notice = Some((text.into(), NOTICE_SECONDS));
    }

    /// Take up what the player chose last time.
    pub fn load_settings(&mut self, storage: &dyn Storage) {
        self.settings = Settings::read(storage);
    }

    fn change_sound(&mut self, storage: &mut dyn Storage, change: impl FnOnce(&mut sound::Settings)) {
        change(&mut self.settings.sound);
        self.settings.write(storage);
        self.say(self.settings.sound.words());
        // a sound to judge the new volume by
        self.sound.play(Cue::Pick, None);
    }

    /// Mouse movement as the player likes it.
    fn steer(&self, mouse: Vec2) -> Vec2 {
        let v = mouse * (self.settings.mouse as f32 / 100.0);
        if self.settings.invert { Vec2::new(v.x, -v.y) } else { v }
    }

    /// How much the camera sees from top to bottom, in degrees.
    pub fn fov(&self) -> f32 {
        if let Some(s) = &self.scene {
            return s.fov(self.settings.fov as f32);
        }
        match self.view {
            View::Walk => self.settings.fov as f32,
            View::Overhead => 50.0,
        }
    }

    /// The player asked for something that can't be done.
    pub(crate) fn refuse(&mut self, why: String) {
        self.sound.play(Cue::Invalid, None);
        self.say(why);
    }

    /// Which areas are the company's: what is shut and what is open.
    pub fn deeds(&self) -> Deeds {
        Deeds::of(self.sim.state())
    }

    /// The hotbar: the empty hand, then its ten slots (None where a slot is free). The back room of a shop has
    /// one of its own.
    pub fn hotbar(&self) -> Vec<Option<EntityType>> {
        let bar = shop::here(self).map_or(self.bar, |r| {
            let tools = shop::tools(r);
            std::array::from_fn(|i| tools.get(i).copied())
        });
        std::iter::once(None).chain(bar).collect()
    }

    /// The hotbar slot of the hand: 0 when it is empty or holds something that is on no slot.
    pub fn slot(&self) -> usize {
        self.hand.and_then(|ty| self.hotbar().iter().position(|s| *s == Some(ty))).unwrap_or(0)
    }

    /// Give every newly buildable type a free hotbar slot, while there are any.
    fn fill_bar(&mut self) {
        let buildable = self.sim.buildable_types();
        if buildable.iter().all(|ty| self.bar_seen.contains(ty) || shop::small(*ty)) {
            return;
        }
        for ty in menu_order().into_iter().filter(|ty| buildable.contains(ty) && !shop::small(*ty)) {
            if self.bar_seen.contains(&ty) {
                continue;
            }
            self.bar_seen.push(ty);
            if let Some(free) = self.bar.iter_mut().find(|s| s.is_none()) {
                *free = Some(ty);
            }
        }
    }

    /// Put `ty` on a hotbar slot; if it was on another one, the two swap.
    fn assign(&mut self, slot: usize, ty: EntityType) {
        let displaced = self.bar[slot];
        if let Some(old) = self.bar.iter().position(|s| *s == Some(ty)) {
            self.bar[old] = displaced;
        }
        self.bar[slot] = Some(ty);
    }

    /// Take something in hand, or empty it. Either way dismantle mode ends.
    pub(crate) fn hold(&mut self, ty: Option<EntityType>) {
        self.hand = ty;
        self.copier = None;
        self.dismantling = false;
        self.run_from = None;
    }

    /// The next hotbar slot with something on it (or the empty hand), going `by` (+1 or -1).
    fn step_slot(&mut self, by: usize) {
        let bar = self.hotbar();
        let mut i = self.slot();
        loop {
            i = (i + by) % bar.len();
            if i == 0 || bar[i].is_some() {
                return self.hold(bar[i]);
            }
        }
    }

    pub(crate) fn toggle(&mut self, panel: Panel) {
        self.from_laptop = false;
        self.panel = if self.panel == Some(panel) { None } else { Some(panel) };
        self.hovered = None;
    }

    /// The cell a machine command (upgrade, automate...) acts on: the open machine's, else the
    /// one aimed at.
    fn acting_cell(&self) -> Option<(i32, i32)> {
        match self.panel {
            Some(Panel::Machine(id)) => self.sim.entity(id).map(|e| (e.x(), e.y())),
            _ => self.target.cell,
        }
    }

    /// Fraction of the next tick already elapsed, for smooth item motion. While the opening plays it runs on past 1:
    /// the sim stands still then, but people and cars do not.
    pub fn alpha(&self) -> f32 {
        if let Some(s) = &self.scene {
            return s.clock() * TICKS_PER_SECOND as f32;
        }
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
        if let Some(s) = &self.scene {
            return s.camera();
        }
        match self.view {
            View::Walk => (self.player.eye(), crate::player::rotation(self.player.yaw, self.player.pitch)),
            View::Overhead => (self.overhead.eye(), self.overhead.rotation()),
        }
    }

    /// Seconds into the game, as everything that moves counts them.
    pub fn now(&self) -> f32 {
        ((self.sim.state().tick as f64 + self.alpha() as f64) / TICKS_PER_SECOND as f64) as f32
    }

    /// Keep the player out of the people and the machines about.
    fn step_aside(&self, p: &mut Player) {
        use crate::player::RADIUS;
        let (y, deeds) = (p.feet.y, self.deeds());
        let free = |to: Vec2| !room::blocked(to, y, RADIUS, deeds) && room::within(to, RADIUS);
        p.feet = self.crowd.make_room(p.feet, self.now(), deeds, free);
    }

    /// Run one frame.
    pub fn frame(&mut self, input: &Input, storage: &mut dyn Storage) {
        self.sound.begin_frame(input.dt, sound::ears(self).0);
        let (panel, tool, menu) = (self.panel, (self.hand, self.dismantling, self.copier.is_some()), self.menu.is_some());
        self.tend_menu(input.dt, storage);
        if let Some((_, t)) = &mut self.notice {
            *t -= input.dt;
            if *t <= 0.0 {
                self.notice = None;
            }
        }
        if let Some((_, t)) = &mut self.said
            && !self.frozen
        {
            *t -= input.dt;
            if *t <= 0.0 {
                self.said = None;
            }
        }
        for c in &input.commands {
            self.command(c.clone(), storage);
        }
        if self.scene.is_some() {
            // the opening began with this frame, or goes on
            return cinema::frame(self, input);
        }
        if self.menu.is_some() {
            if !menu {
                self.sound.play(Cue::MenuOpen, None);
            }
            self.tend_menu(0.0, storage);
            self.rebuild_solid();
            self.target = Target::default();
            self.dragging = None;
            return;
        }
        if menu {
            // the game goes on, or another one starts, with the next frame
            self.sound.play(Cue::MenuClose, None);
            self.fill_bar();
            self.rebuild_solid();
            return;
        }
        self.fill_bar();
        if let Some(Panel::Machine(id)) = self.panel
            && self.sim.entity(id).is_none()
        {
            self.panel = None;
        }
        self.rebuild_solid();
        let free = self.panel.is_none() && !self.frozen;
        match self.view {
            View::Walk => {
                if free && input.pointer_locked {
                    self.player.look(self.steer(input.mouse));
                    if input.wheel > 0.0 {
                        self.command(Command::PrevSlot, storage);
                    } else if input.wheel < 0.0 {
                        self.command(Command::NextSlot, storage);
                    }
                }
                let wish = if free && input.pointer_locked { input.wish } else { Vec2::ZERO };
                let jump = free && input.pointer_locked && input.jump;
                let solid = |x, y| self.solid_at(x, y);
                let mut p = self.player;
                if self.riding {
                    p.ride(input.dt, wish, jump, self.deeds(), solid);
                } else {
                    p.walk(input.dt, wish, input.sprint, jump, self.deeds(), solid);
                }
                self.step_aside(&mut p);
                // wheels make no steps
                let from = if self.riding { p.feet.with_y(self.player.feet.y) } else { self.player.feet };
                self.sound.walked(from, p.feet, (!self.player.grounded(), !p.grounded()), input.sprint);
                self.player = p;
                self.riding &= shop::room_at(p.feet).is_none();
                self.aim();
                if free && input.pointer_locked {
                    self.act(input);
                } else {
                    self.dragging = None;
                }
            }
            View::Overhead => {
                if free {
                    self.overhead.control(input.dt, input.wish, input.turn, input.wheel, room::bounds());
                }
                // a picture keeps what it was set up to show
                if !self.frozen {
                    self.target = Target::default();
                }
                match input.pointer.filter(|_| free && gear::at_work(self)) {
                    Some((at, aspect)) => {
                        self.aim_from_above(gear::ray(self, at, aspect));
                        self.act(input);
                    }
                    None => self.dragging = None,
                }
            }
        }
        if self.panel != panel {
            self.sound.play(if self.panel.is_some() { Cue::MenuOpen } else { Cue::MenuClose }, None);
        } else if (self.hand, self.dismantling, self.copier.is_some()) != tool {
            self.sound.play(Cue::Pick, None);
        }
        self.advance(input.dt);
        talk::follow(self, input.dt);
        errands::follow(self, input.dt);
        guidance::follow(self, input.dt, !input.commands.is_empty());
        if !self.frozen && self.speed > 0 {
            self.autosave_in_time(input.dt, storage);
        }
        self.open_shutters(input.dt);
        sound::hear_jams(self);
    }

    /// An area bought: its shutters go up.
    fn open_shutters(&mut self, dt: f32) {
        let now = self.deeds();
        for t in &mut self.opened {
            t.1 += dt;
        }
        self.opened.retain(|t| t.1 < SHUTTER_SECONDS);
        if now != self.owned {
            for a in AREAS.iter().filter(|a| now.holds(When::Owned(a.id)) && !self.owned.holds(When::Owned(a.id))) {
                self.opened.push((a.id, 0.0));
                self.sound.play(Cue::Shutter, room::shutter_of(a.id));
            }
            self.owned = now;
        }
    }

    /// Is a part of the campus on show, and how far has it been lifted (metres)? Only shutters take their
    /// time to go; the rest of what is there until an area is bought is just gone.
    pub fn part(&self, when: When, shutter: bool) -> Option<f32> {
        if self.deeds().holds(when) {
            return Some(0.0);
        }
        let When::ForSale(id) = when else { return None };
        let (_, t) = self.opened.iter().find(|o| shutter && o.0 == id)?;
        let s = t / SHUTTER_SECONDS;
        Some(s * s * (3.0 - 2.0 * s) * room::GATE_HEIGHT)
    }

    /// From above, only what is on the storey looked at, or under it, shows.
    pub fn storey(&self) -> Option<i32> {
        (self.view == View::Overhead).then(|| level_at(self.overhead.focus.y))
    }

    /// Advance the sim by real time at the chosen speed.
    fn advance(&mut self, dt: f32) {
        if self.frozen {
            return;
        }
        if self.speed == 0 {
            if !self.sim.state().pending.is_empty() {
                self.run_sim(Sim::apply_pending);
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
            self.run_sim(Sim::step);
            ran = true;
        }
        if !ran && !self.sim.state().pending.is_empty() {
            self.run_sim(Sim::apply_pending);
        }
    }

    /// Let the sim move on, and note what happened.
    fn run_sim(&mut self, run: impl FnOnce(&mut Sim) -> Vec<SimEvent>) {
        let before = Marks::before(self.sim.state());
        let events = run(&mut self.sim);
        self.sound.compare(&before, self.sim.state(), &events);
        self.record(events);
    }

    pub(crate) fn record(&mut self, events: Vec<SimEvent>) {
        if let Some(e) = events.iter().rev().find(|e| e.speaker.is_some()) {
            self.said = Some((e.clone(), REMARK_SECONDS));
        }
        self.log.extend(events);
        if self.log.len() > 100 {
            let cut = self.log.len() - 100;
            self.log.drain(..cut);
        }
    }

    pub(crate) fn queue(&mut self, kind: ActionKind) {
        self.sim.queue(Action::new(kind));
    }

    fn command(&mut self, c: Command, storage: &mut dyn Storage) {
        let cell = self.acting_cell();
        let on_foot = self.view == View::Walk;
        let at_work = gear::at_work(self);
        // a menu is all there is while it is open
        let c = match c {
            Command::Close | Command::OpenMenu if self.menu.is_some() => Command::Menu(Act::Back),
            c => c,
        };
        let heard_in_menus = matches!(c, Command::Menu(_) | Command::ToggleFrames | Command::ToggleMute | Command::Louder | Command::Softer | Command::Start(_));
        if self.menu.is_some() && !heard_in_menus {
            return;
        }
        // so is the opening, which hears the rest by itself (`cinema::frame`)
        if self.scene.is_some() && !matches!(c, Command::ToggleFrames | Command::ToggleMute | Command::Louder | Command::Softer) {
            return;
        }
        match c {
            // the number keys pick a reply
            Command::Slot(i) if self.panel == Some(Panel::Talk) => {
                if let Some(i) = i.checked_sub(1) {
                    talk::answer(self, i);
                }
            }
            Command::Answer(i) => talk::answer(self, i),
            Command::Slot(0) => self.hold(None),
            Command::Slot(i) => match (self.panel, self.hovered) {
                // a shop's hotbar has all there is to build there
                (Some(Panel::Build), Some(_)) if shop::here(self).is_some() => {}
                (Some(Panel::Build), Some(ty)) if i <= HOTBAR_SLOTS => match unlock_hint(self.sim.world(), ty) {
                    None => self.assign(i - 1, ty),
                    Some(why) => self.refuse(why),
                },
                _ => {
                    if let Some(&Some(ty)) = self.hotbar().get(i) {
                        self.hold(Some(ty));
                    }
                }
            },
            Command::NextSlot => self.step_slot(1),
            Command::PrevSlot => self.step_slot(HOTBAR_SLOTS),
            Command::Hold(ty) => match unlock_hint(self.sim.world(), ty) {
                None => {
                    self.hold(Some(ty));
                    self.panel = None;
                }
                Some(why) => self.refuse(why),
            },
            Command::ToggleBuildMenu if at_work => self.toggle(Panel::Build),
            Command::Hover(ty) => self.hovered = Some(ty),
            Command::ToggleDismantle if at_work => {
                let on = !self.dismantling;
                self.hold(None);
                self.layer = None;
                self.dismantling = on;
                self.panel = None;
            }
            Command::Interact if on_foot => self.interact(),
            Command::ToggleBuildMenu | Command::ToggleDismantle | Command::Interact => {}
            Command::Use(gear) => gear::take(self, gear),
            Command::OpenMachine(id) => {
                if gear::owns(self, Gear::Laptop) && self.sim.state().machine(id).is_some() {
                    self.panel = Some(Panel::Machine(id));
                    self.from_laptop = true;
                }
            }
            Command::Drive(i) => gear::drive(self, i),
            Command::DismantleOpen => {
                if let Some(Panel::Machine(id)) = self.panel {
                    self.gesture += 1;
                    self.dismantle(id);
                    self.close_panel();
                }
            }
            Command::Rotate if self.dismantling => self.next_layer(),
            Command::Rotate if self.copier.is_some() => {
                if let Some(Copier::Holding(copy)) = &mut self.copier {
                    *copy = copy.turned();
                    self.sound.play(Cue::Rotate, None);
                }
            }
            Command::Rotate => match cell {
                Some((x, y)) if self.hand.is_none() || matches!(self.panel, Some(Panel::Machine(_))) => {
                    self.queue(ActionKind::Rotate { x, y })
                }
                _ => {
                    self.dir = (self.dir + 1) % 4;
                    self.sound.play(Cue::Rotate, None);
                }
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
            Command::ClearJam => {
                if let Some((x, y)) = cell {
                    self.queue(ActionKind::ClearJam { x, y });
                }
            }
            Command::Filter(item) => {
                if let Some((x, y)) = cell {
                    self.queue(ActionKind::SetFilter { x, y, item });
                }
            }
            Command::Hire(level) if !errands::knows(self, level) => self.refuse(format!("{}.", errands::MEET_FIRST)),
            Command::Hire(level) => {
                if let Some((x, y)) = cell {
                    self.queue(ActionKind::Hire { x, y, level });
                }
            }
            Command::Assign(worker) => {
                if let Some((x, y)) = cell {
                    self.queue(ActionKind::Assign { x, y, worker });
                }
            }
            Command::Relieve(worker) => self.queue(ActionKind::Relieve { worker }),
            Command::Recipe(recipe) => {
                if let Some((x, y)) = cell {
                    self.queue(ActionKind::SetRecipe { x, y, recipe: recipe.into() });
                }
            }
            Command::Model(model) => {
                if let Some((x, y)) = cell {
                    self.queue(ActionKind::SetModel { x, y, model: model.into() });
                }
            }
            Command::Undo => self.queue(ActionKind::Undo),
            Command::ToggleResearch => {
                self.toggle(Panel::Research);
            }
            Command::ToggleClients => self.toggle(Panel::Clients),
            Command::ToggleGlossary => {
                self.reading = glossary::at_hand(self).or(self.reading);
                self.toggle(Panel::Glossary);
            }
            Command::Read(subject) => {
                self.reading = Some(subject);
                self.panel = Some(Panel::Glossary);
            }
            Command::TakeOrder(client) if errands::on(self) => self.refuse(format!("{} is on Runway Row, and has an order for you.", errands::speaks_for(client).name)),
            Command::TakeOrder(client) => self.queue(ActionKind::TakeOrder { client: client.into() }),
            Command::Learn(client, recipe) => self.queue(ActionKind::LearnRecipe { client: client.into(), recipe: recipe.into() }),
            Command::BuyGear(id) => self.queue(ActionKind::BuyGear { id: id.into() }),
            Command::Close => {
                if self.panel.is_some() {
                    self.close_panel();
                } else {
                    if self.hand.is_none() && !self.dismantling && self.copier.is_none() {
                        return self.pause_at(None);
                    }
                    self.put_away();
                }
            }
            Command::OpenMenu => self.pause_at(None),
            Command::Menu(a) => self.act_menu(a, storage),
            Command::Pause => self.speed = if self.speed == 0 { 1 } else { 0 },
            Command::Faster => {
                let i = SPEEDS.iter().position(|&s| s == self.speed).unwrap_or(1);
                self.speed = SPEEDS[(i + 1).min(SPEEDS.len() - 1)];
            }
            Command::Slower => {
                let i = SPEEDS.iter().position(|&s| s == self.speed).unwrap_or(1);
                self.speed = SPEEDS[i.saturating_sub(1)];
            }
            Command::ToggleKeys => self.all_keys = !self.all_keys,
            Command::ToggleFrames => {
                self.show_frames = !self.show_frames;
                self.frames.reset();
            }
            Command::ToggleView => {
                self.view = match self.view {
                    View::Walk => {
                        self.overhead.focus = self.player.feet.with_y(floor_of(level_at(self.player.feet.y)));
                        self.overhead.yaw = self.player.yaw;
                        View::Overhead
                    }
                    View::Overhead => {
                        let f = self.overhead.focus;
                        // where there is room to stand; else where they were
                        if room::open_to(f, self.deeds()) {
                            self.player = Player::at(f, self.overhead.yaw, -0.2);
                        }
                        View::Walk
                    }
                };
            }
            Command::OtherStorey => {
                let f = &mut self.overhead.focus;
                f.y = floor_of(1 - level_at(f.y));
            }
            Command::Save => self.quick_save(storage),
            Command::Load => self.pause_at(Some(Page::Load)),
            Command::Start(start) => self.start(start),
            Command::Buy(upgrade) => self.queue(ActionKind::Buy { upgrade }),
            Command::Pitch if errands::on(self) => self.refuse(format!("{}.", errands::PITCH_THERE)),
            Command::Pitch => self.queue(ActionKind::Pitch),
            Command::Train => self.train(),
            Command::SkipTutorial => self.queue(ActionKind::SkipTutorial),
            Command::SkipScene => {}
            Command::GotIt => guidance::got_it(self),
            Command::AskAurora => guidance::ask(self),
            Command::Pin(item) => self.queue(ActionKind::Pin { item }),
            Command::DismissTip(tip) => self.queue(ActionKind::DismissTip { tip }),
            Command::ToggleMute => self.change_sound(storage, |s| s.muted = !s.muted),
            Command::Louder => self.change_sound(storage, |s| s.turn(1)),
            Command::Softer => self.change_sound(storage, |s| s.turn(-1)),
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
                .find(|e| e.ty().machine().and_then(|m| building(m).supplies).is_some_and(|s| s.unit == Unit::TokS))
                .map(|e| (e.x(), e.y()))
        };
        match aimed.or_else(server) {
            Some((x, y)) => self.queue(ActionKind::StartTraining { research, x, y }),
            None => self.say("Training needs a server on a compute network."),
        }
    }

    /// The tier the build tool lays a belt or line at.
    pub fn lay_tier(&mut self, ty: EntityType) -> Option<usize> {
        let carries = match ty.machine().and_then(|m| building(m).link.as_ref()) {
            Some(link) => Some(link.carries),
            None => ConnectionType::of(ty),
        };
        carries.map(|c| connection_tiers(self.sim.world(), c).lay)
    }

    /// $ the thing in hand costs, if this game charges.
    pub fn hand_price(&mut self) -> Option<f64> {
        let ty = self.hand?;
        let tier = self.lay_tier(ty).unwrap_or(0);
        if let Some(r) = shop::here(self) {
            return Some(shop::price(self, r, ty, tier).0);
        }
        if !charges(self.sim.state()) {
            return None;
        }
        Some(price_of(ty, tier))
    }

    /// Close the open window. A panel opened from the laptop goes back to it.
    fn close_panel(&mut self) {
        let machine = matches!(self.panel, Some(Panel::Machine(_)));
        self.panel = (machine && self.from_laptop).then_some(Panel::Laptop);
        self.from_laptop = false;
    }

    /// With the drone: what the pointer is on, on the storey the map shows. The first building in the way of the
    /// ray, or the floor.
    pub(crate) fn aim_from_above(&mut self, (eye, dir): (Vec3, Vec3)) {
        let floor = floor_of(level_at(self.overhead.focus.y));
        if dir.y > -1e-3 {
            return;
        }
        let to = |y: f32| (eye.y - y).max(0.0) / -dir.y;
        let (mut t, end) = (to(floor + TALLEST), to(floor));
        let mut p = eye + dir * t;
        while t < end {
            p = eye + dir * t;
            if cell_at(p).and_then(|(x, y)| self.solid_at(x, y)).is_some_and(|h| p.y - floor < h) {
                break;
            }
            t += 0.1;
        }
        if t >= end {
            p = eye + dir * end;
        }
        let Some(cell) = cell_at(p.with_y(floor)) else { return };
        self.point_at(cell, p, Vec3::ZERO);
    }

    /// March along the view ray: the first solid building, or the ground, is the target.
    pub(crate) fn aim(&mut self) {
        self.target = Target { person: talk::aimed(self), ..Target::default() };
        if self.target.person.is_some() && self.hand.is_none() && !self.dismantling && self.copier.is_none() {
            // they are what one is looking at, not the floor behind them
            return;
        }
        let origin = self.player.eye();
        let dir = self.player.forward();
        let deeds = self.deeds();
        let mut hit = None;
        let mut t = 0.0;
        let reach = gear::reach(self);
        while t < reach {
            let p = origin + dir * t;
            let cell = cell_at(p);
            let over = p.y - floor_of(level_at(p.y));
            let ground = room::ground_at(Vec2::new(p.x, p.z), p.y + 0.1);
            if p.y <= ground || cell.and_then(|(x, y)| self.solid_at(x, y)).is_some_and(|h| (0.0..h).contains(&over)) {
                hit = cell.map(|c| (c, p));
                break;
            }
            if room::hides(p, deeds) {
                return;
            }
            t += 0.05;
        }
        let Some((cell, point)) = hit else { return };
        self.point_at(cell, point, dir);
    }

    /// The crosshair is on `cell`, at `point`, looking `f`: what is there, and what the tool in hand would do.
    fn point_at(&mut self, cell: (i32, i32), point: Vec3, f: Vec3) {
        let st = self.sim.state();
        if cell.0 < 0 || cell.1 < 0 || cell.0 >= st.width || cell.1 >= st.height {
            return;
        }
        self.target.cell = Some(cell);
        let layers = self.layers_at(cell);
        let preferred = layers.iter().find(|(l, _)| self.dismantling && Some(*l) == self.layer);
        self.target.entity = preferred.or(layers.first()).map(|&(_, id)| id);
        if self.copier.is_some() {
            return gear::aim(self, cell);
        }
        let Some(ty) = self.hand else { return };
        if is_run(ty) {
            return self.aim_run(ty, Aim { cell, at: Vec2::new(point.x, point.z) });
        }
        let size = size_of(ty);
        // The aimed cell is the footprint's near edge, centred across the view: a big building
        // goes in front of the player rather than on top of them.
        let centred = |c: i32| c - (size - 1) / 2;
        let ahead = |c: i32, d: f32| if d >= 0.0 { c } else { c - (size - 1) };
        let anchor = if f == Vec3::ZERO {
            (centred(cell.0), centred(cell.1))
        } else if f.x.abs() > f.z.abs() { (ahead(cell.0, f.x), centred(cell.1)) } else { (centred(cell.0), ahead(cell.1, f.z)) };
        self.target.anchor = Some(anchor);
        self.target.blocked = self.why_not(ty, anchor);
    }

    /// With a belt or line in hand: what a click here would start or finish.
    fn aim_run(&mut self, ty: EntityType, aim: Aim) {
        let tier = self.lay_tier(ty).unwrap_or(0);
        let (from, to) = match self.run_from {
            Some(from) => (from, Some(aim)),
            None => (aim, None),
        };
        let run = run::plan(self.sim.world(), ty, tier, from, to, self.dir);
        let ok = run.problem.is_none();
        self.target.cells = run.pieces.iter().map(|&(c, _)| c).chain(run.turned.map(|t| t.0)).map(|c| (c, ok)).collect();
        if self.target.cells.is_empty() {
            // nothing to lay yet: it continues what stands here
            self.target.cells.push((aim.cell, ok));
        }
        self.target.anchor = Some(run.pieces.last().map_or(aim.cell, |p| p.0));
        self.target.blocked = run.problem.clone();
        self.target.aim = Some(aim);
        self.target.run = Some(run);
    }

    /// What is on a cell, layer by layer: the building or belt first, then the lines.
    fn layers_at(&mut self, (x, y): (i32, i32)) -> Vec<(Layer, u32)> {
        [Layer::Building, Layer::PowerLine, Layer::ComputeLine]
            .into_iter()
            .filter_map(|l| self.sim.entity_at(x, y, l).map(|e| (l, e.id())))
            .collect()
    }

    /// Dismantle mode: how many things share the cell aimed at.
    pub fn stacked(&mut self) -> usize {
        self.target.cell.map_or(0, |c| self.layers_at(c).len())
    }

    /// Dismantle mode: point at the next thing on the same cell.
    fn next_layer(&mut self) {
        let Some(cell) = self.target.cell else { return };
        let layers = self.layers_at(cell);
        if let Some(i) = layers.iter().position(|(_, id)| Some(*id) == self.target.entity) {
            self.layer = Some(layers[(i + 1) % layers.len()].0);
        }
    }

    /// Talk to the person or open the panel of the machine aimed at, or close what is open of the two.
    fn interact(&mut self) {
        if let Some(Panel::Machine(_) | Panel::Talk) = self.panel {
            self.close_panel();
        } else if let Some(who) = self.target.person {
            talk::begin(self, who);
        } else if let Some(id) = self.target.entity.filter(|&id| self.sim.state().machine(id).is_some()) {
            self.panel = Some(Panel::Machine(id));
        }
    }

    /// Remove one entity and say what came back for it. Undoable, with the rest of its gesture.
    fn dismantle(&mut self, id: u32) {
        let Some(v) = dismantle_view(self.sim.world(), id) else { return };
        let e = &self.sim.state().entities[&id];
        let layer = match e.ty() {
            EntityType::Line(LineType::PowerLine) => RemoveLayer::PowerLine,
            EntityType::Line(LineType::ComputeLine) => RemoveLayer::ComputeLine,
            _ => RemoveLayer::Building,
        };
        let kind = ActionKind::Remove { x: e.x(), y: e.y(), layer: Some(layer) };
        self.sim.queue(Action::grouped(kind, self.gesture as f64));
        let back = v.refund.map(|r| format!(": {} back", money(r))).unwrap_or_default();
        self.say(format!("{} dismantled{back}", v.name));
    }

    /// Why `ty` can't be built at `anchor` right now, if it can't.
    fn why_not(&mut self, ty: EntityType, anchor: (i32, i32)) -> Option<String> {
        let tier = self.lay_tier(ty).unwrap_or(0);
        let mut view = placement_view(self.sim.world(), ty, anchor.0, anchor.1, tier);
        let body = if solid(ty) { self.player.body_cells() } else { Vec::new() };
        let stood_on = |c: (i32, i32)| body.contains(&c);
        if view.cells.iter().any(|c| stood_on((c.x, c.y))) {
            view.problems.push("You are standing there".into());
        }
        self.target.cells = view.cells.iter().map(|c| ((c.x, c.y), c.free && !stood_on((c.x, c.y)))).collect();
        self.target.manages = agents_in_reach(self.sim.world(), ty, anchor.0, anchor.1);
        (!view.problems.is_empty()).then(|| view.problems.join(". "))
    }

    fn place(&mut self, ty: EntityType, (x, y): (i32, i32), dir: Dir) {
        let model = ty.machine().filter(|&m| building(m).agent.is_some()).map(|_| self.sim.newest_model());
        let tier = self.lay_tier(ty).map(|t| t as i64);
        let kind = ActionKind::Place { ty, x, y, dir: Some(dir), model, tier };
        self.sim.queue(Action::grouped(kind, self.gesture as f64));
    }

    /// Call off the run being laid; with none, empty the hand.
    fn put_away(&mut self) {
        if self.copier.is_some() {
            gear::call_off(self);
        } else if self.run_from.take().is_none() {
            self.hold(None);
        }
    }

    /// Left click builds (belts and lines: see `lay`) or, in dismantle mode, removes
    /// (held, it sweeps up belts or lines of the same kind). Right click puts the tool away.
    fn act(&mut self, input: &Input) {
        if input.primary_pressed {
            self.gesture += 1;
        }
        if input.secondary_pressed {
            self.put_away();
        }
        if self.dismantling {
            return self.sweep(input);
        }
        if self.copier.is_some() {
            if input.primary_pressed {
                gear::click(self, self.gesture as f64);
            }
            return;
        }
        if (self.touch || self.view == View::Overhead) && self.hand.is_none() && input.primary_pressed {
            // by touch, a tap uses what the crosshair points at; over the map, a click what the pointer is on
            return self.interact();
        }
        let Some(ty) = self.hand else { return };
        if is_run(ty) {
            return self.lay(ty, input);
        }
        let Some(anchor) = self.target.anchor else { return };
        if input.primary_pressed {
            match self.target.blocked.clone() {
                Some(why) => self.refuse(why),
                None => self.place(ty, anchor, self.dir),
            }
        }
    }

    /// With a belt or line in hand: one click picks where the run starts, the next where it ends.
    /// Holding the button from the start to the end does the same in one go.
    fn lay(&mut self, ty: EntityType, input: &Input) {
        let Some(aim) = self.target.aim else {
            self.dragging = self.dragging.filter(|_| input.primary_held);
            return;
        };
        if input.primary_pressed && self.run_from.is_none() {
            if let Some(why) = self.target.blocked.clone() {
                return self.refuse(why);
            }
            // it sets off the way the port or belt it starts at points
            if let Some(d) = run::heading(self.sim.world(), ty, aim) {
                self.dir = d;
            }
            self.run_from = Some(aim);
            self.dragging = Some(0.0);
            self.sound.play(Cue::Pick, None);
            return;
        }
        let dragged = self.dragging.is_some_and(|held| held >= DRAG_SECONDS) && self.run_from.is_some_and(|from| from.cell != aim.cell);
        let released = self.dragging.is_some() && !input.primary_held;
        self.dragging = self.dragging.filter(|_| input.primary_held).map(|held| held + input.dt);
        if self.run_from.is_none() || !(input.primary_pressed || released && dragged) {
            return;
        }
        if let Some(why) = self.target.blocked.clone() {
            return self.refuse(why);
        }
        let Some(run) = self.target.run.clone() else { return };
        if let Some(((x, y), turns)) = run.turned {
            for _ in 0..turns {
                self.sim.queue(Action::grouped(ActionKind::Rotate { x, y }, self.gesture as f64));
            }
        }
        for (cell, dir) in run.pieces {
            self.place(ty, cell, dir);
        }
        self.run_from = None;
    }

    /// Dismantle mode's click: one building, or as many belts or lines of one kind as it sweeps.
    fn sweep(&mut self, input: &Input) {
        if !input.primary_held {
            self.sweeping = None;
        }
        let Some(id) = self.target.entity else { return };
        let ty = self.sim.state().entities[&id].ty();
        if input.primary_pressed {
            self.sweeping = (!solid(ty)).then_some(ty);
            self.dismantle(id);
        } else if input.primary_held && self.sweeping == Some(ty) {
            self.dismantle(id);
        }
    }
}
