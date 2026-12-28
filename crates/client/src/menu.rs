//! The title screen, the pause menu and the screens behind them: what is on each, in words and buttons,
//! and what the buttons do. The sim stands still while any of them is open (`Game::advance`). How they look
//! is the adapter's business.

use autonation_sim::cash::money;
use autonation_sim::inspect::{company_view, current_round};

use crate::capture;
use crate::game::{Command, Game, Start, View};
use crate::hud::{Button, Section, Tone, Weight, play_time};
use crate::icons::{Icon, Sign};
use crate::keys::{Bind, CLEAR, ESCAPE, Key, Meant};
use crate::row;
use crate::saves::{self, AUTOSAVE_SECONDS, Found, Head, NAME_LENGTH, Place, Storage, ago};
use crate::settings::{Dial, Reading, Tab};
use crate::sound::Cue;
use crate::version;

/// The name over the title screen, and what it is about.
pub const TITLE: &str = "Autonation";
pub const TAGLINE: &str = "Found a company. Hire people. Replace them.";
/// The viewpoint behind the title screen, and the game time that ran before it.
const BACKDROP: &str = "title";
const BACKDROP_TICKS: u32 = 2400;
/// The view behind the title turns this far to each side (radians), once in this many seconds.
const SWAY: (f32, f32) = (0.05, 40.0);
/// Leaving within these seconds of the last save asks nothing.
const HARDLY_PLAYED: u64 = 30;

/// Which menu is open: its first page and what is behind it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Home {
    /// no game is being played
    Title,
    /// a game waits
    Pause,
}

/// Where the player wants to go, away from the game being played.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Away {
    Title,
    Quit,
    Load(Place),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Page {
    /// the title screen's or the pause menu's own buttons
    Home,
    New,
    Load,
    Save,
    /// what to call the save in this slot
    Name(usize),
    /// what was not saved will be lost
    Leaving(Away),
    /// starting another company will write over the only copy of the last one
    StartOver,
    Settings(Tab),
}

/// The menu while it is open.
#[derive(Clone, Debug, PartialEq)]
pub struct Menu {
    pub home: Home,
    /// the pages opened on top of the first one
    pages: Vec<Page>,
    /// what is saved, once looked up
    files: Option<Vec<(Place, Found)>>,
    now: u64,
    /// the name being typed
    pub name: String,
    /// the action waiting for its new key
    pub listening: Option<Bind>,
    clock: f32,
}

impl Menu {
    pub fn new(home: Home) -> Menu {
        Menu { home, pages: Vec::new(), files: None, now: 0, name: String::new(), listening: None, clock: 0.0 }
    }

    pub fn page(&self) -> &Page {
        self.pages.last().unwrap_or(&Page::Home)
    }

    /// Letters go to a name instead of doing what their keys do.
    pub fn typing(&self) -> bool {
        matches!(self.page(), Page::Name(_))
    }

    fn files(&self) -> &[(Place, Found)] {
        self.files.as_deref().unwrap_or_default()
    }

    fn head(&self, place: Place) -> Option<&Head> {
        self.files().iter().find(|(p, _)| *p == place)?.1.head()
    }
}

/// What the buttons of the menus do.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Open(Page),
    /// one page back; from the first page of the pause menu, back to the game
    Back,
    /// keep the game in this slot, under the name typed
    SaveTo(usize),
    Load(Place),
    /// leave without asking again
    Leave(Away),
    /// a new game; the seed is picked here
    Start(Start),
    /// put the autosave in a free slot, then start a new company
    KeepAndStart(usize),
    /// the opening once more
    Opening,
    Type(char),
    Erase,
    /// Enter: the page's main button
    Accept,
    /// another page of the settings, in place of this one
    Turn(Tab),
    Set(Dial, i8),
    /// every setting of a page as it comes
    Reset(Tab),
    /// wait for a key for this action
    Listen(Bind),
    /// the key pressed while waiting, by its code
    Press(String),
}

/// The company being played, as its saves know it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Company {
    pub name: String,
    /// 0 until it is first saved
    pub id: u64,
    /// the slot the player keeps it in
    pub slot: Option<usize>,
    /// the tick of its last save, of either kind
    pub saved: u64,
    /// seconds played since the last autosave
    pub since: f32,
    /// it came with the game, for a look at something: it saves itself only once the player keeps it in a slot
    pub ready_made: bool,
}

// ---------------------------------------------------------------- what is on the screens

/// One thing on a menu page, top to bottom.
#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    Say(String, Tone),
    Buttons(Section),
    Dials(Vec<DialRow>),
    /// what each key does, in columns
    Keys(Vec<KeyColumn>),
    /// a line to type in, with what is in it
    Field { label: String, text: String },
}

/// A setting, and the buttons that change it.
#[derive(Clone, Debug, PartialEq)]
pub struct DialRow {
    pub reading: Reading,
    pub less: Command,
    pub more: Command,
}

#[derive(Clone, Debug, PartialEq)]
pub struct KeyColumn {
    pub title: &'static str,
    pub rows: Vec<KeyRow>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct KeyRow {
    pub does: &'static str,
    pub cap: String,
    /// "also Rotate"; empty when nothing is wrong
    pub note: String,
    /// waiting for the new key
    pub listening: bool,
    pub command: Command,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Screen {
    pub home: Home,
    /// the home page: a narrow column; the others get a window
    pub narrow: bool,
    pub title: String,
    pub subtitle: String,
    pub blocks: Vec<Block>,
    pub back: Option<Button>,
    /// at the foot of the title screen
    pub footnote: String,
}

fn act(label: impl Into<String>, a: Act) -> Button {
    Button::new(label, Command::Menu(a))
}

fn buttons(title: &str, columns: usize, buttons: Vec<Button>) -> Block {
    Block::Buttons(Section { title: title.into(), columns, buttons })
}

fn sign(s: Sign) -> Option<Icon> {
    Some(Icon::Sign(s))
}

/// "Garage, 0:12:40".
fn progress(h: &Head) -> String {
    format!("{}{}, played {}", if h.campaign { "" } else { "Sandbox at " }, h.round, play_time(h.tick))
}

fn details(h: &Head, now: u64) -> String {
    let when = ago(h.saved_at, now);
    if when.is_empty() { progress(h) } else { format!("{}\nSaved {when}", progress(h)) }
}

/// A card for a place in the list of saves. `to_save`: a click writes there instead of reading.
fn place_card(m: &Menu, place: Place, found: &Found, to_save: bool) -> Button {
    let command = match (to_save, place) {
        (true, Place::Slot(n)) => Act::Open(Page::Name(n)),
        _ => Act::Load(place),
    };
    let base = Button { badge: place.title(), ..act("", command) };
    match found {
        Found::Nothing => Button { label: "Empty".into(), detail: if to_save { "Save here".into() } else { "Nothing saved here".into() }, enabled: to_save, ..base },
        Found::Game(h) => Button { label: h.name.clone(), detail: details(h, m.now), icon: sign(Sign::Valuation), ..base },
        Found::Broken(why) => Button {
            label: if to_save { "Damaged save".into() } else { "Can't be loaded".into() },
            detail: why.clone(),
            icon: sign(Sign::Warning),
            badge_tone: Tone::Bad,
            enabled: to_save,
            ..base
        },
    }
}

fn free_slot(m: &Menu) -> Option<usize> {
    m.files().iter().find_map(|(p, f)| match (p, f) {
        (Place::Slot(n), Found::Nothing) => Some(*n),
        _ => None,
    })
}

fn home_page(g: &mut Game, m: &Menu) -> Vec<Block> {
    let primary = |b: Button| Button { weight: Weight::Primary, ..b };
    let mut list = Vec::new();
    match m.home {
        Home::Title => {
            if let Some((place, h)) = saves::latest(m.files()) {
                let detail = format!("{}: {}", h.name, progress(h));
                list.push(primary(Button { detail, ..act("Continue", Act::Load(place)) }));
            }
            let new = act("New game", Act::Open(Page::New));
            list.push(if list.is_empty() { primary(new) } else { new });
            list.push(Button { enabled: m.files().iter().any(|(_, f)| *f != Found::Nothing), ..act("Load game", Act::Open(Page::Load)) });
            list.push(act("Settings", Act::Open(Page::Settings(Tab::shown(g.desktop)[0]))));
        }
        Home::Pause => {
            list.push(primary(Button { key: if g.touch { String::new() } else { "Esc".into() }, ..act("Resume", Act::Back) }));
            list.push(act("Save game", Act::Open(Page::Save)));
            list.push(act("Load game", Act::Open(Page::Load)));
            list.push(act("Settings", Act::Open(Page::Settings(Tab::shown(g.desktop)[0]))));
            list.push(act("Main menu", Act::Open(Page::Leaving(Away::Title))));
        }
    }
    if g.desktop {
        list.push(act("Quit to desktop", if m.home == Home::Title { Act::Leave(Away::Quit) } else { Act::Open(Page::Leaving(Away::Quit)) }));
    }
    vec![buttons("", 1, list)]
}

/// Companies do, but for the ones that came with the game and nobody kept.
fn saves_itself(g: &Game) -> bool {
    g.sim.state().campaign && (!g.company.ready_made || g.company.slot.is_some())
}

fn new_page(at_title: bool) -> Vec<Block> {
    let b = |label: &str, detail: &str, start: Start| Button { detail: detail.into(), ..act(label, Act::Start(start)) };
    let mut play = vec![
        Button { weight: Weight::Primary, ..b("New company", "From an empty Garage to the stock exchange, and what comes after", Start::Tutorial(0)) },
        b("Sandbox", "The whole campus, empty. Everything is unlocked and free", Start::Sandbox(0)),
    ];
    play.push(b("Test map", "Every building and every recipe there is, each at work on a stand. Everything is open", Start::TestMap));
    if row::OPEN {
        play.push(b("Hire & Sons", "The first job in town, from the moment its owner asks for you", Start::AgencyAsks));
    }
    let mut blocks = vec![
        buttons("Play", play.len(), play),
        buttons(
            "Look around a finished factory (sandboxes)",
            4,
            vec![
                b("Garage line", "The first phase, run by people", Start::Garage),
                b("Seed line", "The Garage line with an AI lab at its end", Start::Seed),
                b("Series A line", "People and AI together", Start::SeriesA),
                b("Product line", "One line that makes everything the rounds ask for, up to Series B", Start::Products),
                b("Company line", "Agents only: model 3.0, agent suites and a Boardroom", Start::Company),
                b("Halls line", "A coder hive, its manager, a turbine hall and a GPU hall in the yard", Start::Halls),
                b("Public company", "After the IPO: model 6.0 at work and on the leaderboard", Start::AfterIpo),
                b("Belt junctions", "Splitters, mergers and smart splitters", Start::Junctions),
            ],
        ),
    ];
    // from a game being played it would mean leaving that
    if at_title {
        let again = Button { detail: "How the company began. A new company starts with it".into(), ..act("Watch the opening", Act::Opening) };
        blocks.push(buttons("Story", 4, vec![again]));
    }
    blocks
}

fn settings_page(g: &Game, m: &Menu, tab: Tab) -> Vec<Block> {
    let tab_button = |t: Tab| Button { weight: if t == tab { Weight::Primary } else { Weight::Normal }, ..act(t.title(), Act::Turn(t)) };
    let tabs: Vec<Button> = Tab::shown(g.desktop).into_iter().map(tab_button).collect();
    let dials = tab.dials(g.desktop).into_iter().map(|d| DialRow {
        reading: d.read(&g.settings, &g.resolutions),
        less: Command::Menu(Act::Set(d, -1)),
        more: Command::Menu(Act::Set(d, 1)),
    });
    let mut out = vec![buttons("", tabs.len(), tabs), Block::Dials(dials.collect())];
    if tab == Tab::Controls && !g.touch {
        let keys = &g.settings.keys;
        let double: Vec<Bind> = Bind::ALL.iter().copied().filter(|b| !keys.conflicts(*b).is_empty()).collect();
        out.push(match (m.listening, double.as_slice()) {
            (Some(b), _) => Block::Say(format!("Press the new key for \"{}\". Esc keeps the old one, Delete leaves it without a key.", b.does()), Tone::Warn),
            (None, []) => Block::Say("Click a key to change it. Esc and the mouse buttons are fixed.".into(), Tone::Plain),
            (None, all) => Block::Say(format!("{} actions share a key with another. Such a key does all of them at once.", all.len()), Tone::Bad),
        });
        let mut columns: Vec<KeyColumn> = Vec::new();
        for &b in Bind::ALL {
            if columns.last().is_none_or(|c| c.title != b.group()) {
                columns.push(KeyColumn { title: b.group(), rows: Vec::new() });
            }
            let also: Vec<&str> = keys.conflicts(b).into_iter().map(Bind::does).collect();
            columns.last_mut().expect("just added").rows.push(KeyRow {
                does: b.does(),
                cap: if m.listening == Some(b) { "...".into() } else { keys.of(b).map_or("none", Key::cap).into() },
                note: if also.is_empty() { String::new() } else { format!("also {}", also.join(", ")) },
                listening: m.listening == Some(b),
                command: Command::Menu(Act::Listen(b)),
            });
        }
        out.push(Block::Keys(columns));
    }
    out.push(buttons("", 3, vec![act("Back to the usual settings", Act::Reset(tab))]));
    out
}

/// "4 minutes" since the last save.
fn at_stake(g: &Game) -> String {
    let minutes = g.unsaved_ticks() / (20 * 60);
    match minutes {
        0 => "less than a minute".into(),
        1 => "a minute".into(),
        n => format!("{n} minutes"),
    }
}

pub fn screen(g: &mut Game) -> Option<Screen> {
    let m = g.menu.clone()?;
    let danger = |b: Button| Button { weight: Weight::Danger, ..b };
    let primary = |b: Button| Button { weight: Weight::Primary, ..b };
    let mut s = Screen {
        home: m.home,
        narrow: *m.page() == Page::Home,
        title: String::new(),
        subtitle: String::new(),
        blocks: Vec::new(),
        back: (*m.page() != Page::Home).then(|| Button { key: if g.touch { String::new() } else { "Esc".into() }, ..act("Back", Act::Back) }),
        footnote: String::new(),
    };
    match m.page() {
        Page::Home => {
            (s.title, s.subtitle) = match m.home {
                Home::Title => (TITLE.into(), TAGLINE.into()),
                Home::Pause => {
                    let w = g.sim.world();
                    let worth = format!("{}, valued at {}", current_round(w), money(company_view(w).valuation));
                    ("Paused".into(), format!("{}\n{worth}", g.company.name))
                }
            };
            s.blocks = home_page(g, &m);
            if m.home == Home::Title {
                s.footnote = format!("No agents were harmed. Several were promoted.\nVersion {}", version());
            }
        }
        Page::New => {
            s.title = "New game".into();
            s.blocks = new_page(m.home == Home::Title);
        }
        Page::Load => {
            s.title = "Load game".into();
            let card = |p: Place| m.files().iter().filter(move |(q, _)| *q == p).map(|(p, f)| place_card(&m, *p, f, false)).collect::<Vec<_>>();
            s.blocks = vec![buttons("", 1, card(Place::Auto)), buttons("", 3, Place::slots().flat_map(card).collect())];
        }
        Page::Save => {
            s.title = "Save game".into();
            let cards = m.files().iter().filter(|(p, _)| *p != Place::Auto).map(|(p, f)| place_card(&m, *p, f, true)).collect();
            s.blocks = vec![buttons("", 3, cards)];
            if saves_itself(g) {
                s.blocks.push(Block::Say(format!("The game also saves itself every {} minutes, and when you leave.", AUTOSAVE_SECONDS as u32 / 60), Tone::Plain));
            } else {
                let what = if g.sim.state().campaign { "This company came with the game: it saves itself once you keep it in a slot." } else { "A sandbox does not save itself." };
                s.blocks.push(Block::Say(what.into(), Tone::Plain));
            }
        }
        Page::Name(slot) => {
            s.title = format!("Save in slot {slot}");
            s.blocks.push(Block::Field { label: "Name".into(), text: m.name.clone() });
            let there = m.head(Place::Slot(*slot)).filter(|h| h.company == 0 || h.company != g.company.id);
            let save = act(if there.is_some() { "Replace and save" } else { "Save" }, Act::SaveTo(*slot));
            if let Some(h) = there {
                s.blocks.push(Block::Say(format!("This replaces {} ({}).", h.name, progress(h)), Tone::Plain));
            }
            let save = Button { key: if g.touch { String::new() } else { "Enter".into() }, enabled: !m.name.trim().is_empty(), ..save };
            s.blocks.push(buttons("", 1, vec![if there.is_some() { danger(save) } else { primary(save) }]));
        }
        Page::Leaving(to) => {
            s.title = "Leave without saving?".into();
            s.blocks.push(Block::Say(format!("You would lose {} of {}.", at_stake(g), g.company.name), Tone::Plain));
            let go = match to {
                Away::Title => "Leave",
                Away::Quit => "Quit",
                Away::Load(_) => "Load",
            };
            s.blocks.push(buttons("", 2, vec![primary(act("Save first", Act::Open(Page::Save))), danger(act(format!("{go} without saving"), Act::Leave(*to)))]));
        }
        Page::Settings(tab) => {
            s.title = "Settings".into();
            s.blocks = settings_page(g, &m, *tab);
        }
        Page::StartOver => {
            s.title = "Start another company?".into();
            let Some(h) = saves::only_in_autosave(m.files()) else { return Some(s) };
            s.blocks.push(Block::Say(format!("{} ({}) is only in the autosave, and the new company will take its place.", h.name, progress(h)), Tone::Plain));
            let mut choices = Vec::new();
            if let Some(n) = free_slot(&m) {
                choices.push(primary(act(format!("Keep it in slot {n} and start"), Act::KeepAndStart(n))));
            }
            choices.push(danger(act("Start and let it go", Act::Start(Start::Tutorial(0)))));
            s.blocks.push(buttons("", choices.len(), choices));
        }
    }
    Some(s)
}

// ---------------------------------------------------------------- what the buttons do

impl Game {
    /// The title screen, over a Garage at work that stands still.
    pub fn title() -> Game {
        let mut sim = Start::Garage.sim();
        sim.run(BACKDROP_TICKS);
        let mut g = Game::with_sim(sim);
        capture::apply_viewpoint(&mut g, BACKDROP);
        g.menu = Some(Menu::new(Home::Title));
        g
    }

    /// What the keys of this frame ask for, by their codes: the ones held, and the ones just pressed. Esc is
    /// always close, back or pause; a menu that waits for a key, or for a name, gets the rest itself.
    pub fn read_keys(&self, held: &[String], pressed: &[String]) -> Meant {
        let mut meant = Meant::default();
        if self.menu.as_ref().is_some_and(|m| m.listening.is_some()) {
            meant.commands = pressed.first().map(|code| Command::Menu(Act::Press(code.clone()))).into_iter().collect();
            return meant;
        }
        if !self.menu.as_ref().is_some_and(Menu::typing) {
            let known = |codes: &[String]| codes.iter().filter_map(|c| Key::named(c)).collect::<Vec<_>>();
            meant = self.settings.keys.read(&known(held), &known(pressed), self.view);
        }
        if pressed.iter().any(|c| c == ESCAPE) {
            meant.commands.push(Command::Close);
        }
        meant
    }

    pub fn at_title(&self) -> bool {
        self.menu.as_ref().is_some_and(|m| m.home == Home::Title)
    }

    /// Open the pause menu, at one of its pages.
    pub(crate) fn pause_at(&mut self, page: Option<Page>) {
        let mut m = Menu::new(Home::Pause);
        m.pages.extend(page);
        m.name = self.company.name.clone();
        self.menu = Some(m);
        self.panel = None;
        self.run_from = None;
    }

    /// Ticks played since the company was last saved.
    pub fn unsaved_ticks(&self) -> u64 {
        self.sim.state().tick.saturating_sub(self.company.saved)
    }

    /// Before each frame of an open menu: what is saved, and the view behind the title.
    pub(crate) fn tend_menu(&mut self, dt: f32, storage: &dyn Storage) {
        let frozen = self.frozen;
        let Some(m) = &mut self.menu else { return };
        if m.files.is_none() {
            m.files = Some(saves::list(storage));
            m.now = storage.now();
        }
        if m.home == Home::Title && !frozen && self.view == View::Walk {
            let turn = |t: f32| SWAY.0 * (t / SWAY.1 * std::f32::consts::TAU).sin();
            self.player.yaw += turn(m.clock + dt) - turn(m.clock);
            m.clock += dt;
        }
    }

    pub(crate) fn act_menu(&mut self, a: Act, storage: &mut dyn Storage) {
        let Some(m) = &mut self.menu else { return };
        let playing = m.home == Home::Pause;
        match a {
            Act::Open(Page::Leaving(to)) => self.leave(to, storage),
            Act::Open(page) => {
                if let Page::Name(slot) = page {
                    // the company keeps its name; a sandbox gets one too
                    let own = m.head(Place::Slot(slot)).filter(|h| h.company != 0 && h.company == self.company.id).map(|h| h.name.clone());
                    m.name = own.unwrap_or_else(|| self.company.name.clone());
                }
                m.pages.push(page);
                self.sound.play(Cue::Pick, None);
            }
            Act::Back => {
                if m.pages.pop().is_none() && playing {
                    self.menu = None;
                }
            }
            Act::SaveTo(slot) => {
                let name = m.name.trim().to_string();
                if name.is_empty() {
                    return;
                }
                self.company.name = name;
                if self.keep(Place::Slot(slot), storage) {
                    self.company.slot = Some(slot);
                    self.menu = None;
                }
            }
            Act::Load(place) => self.leave(Away::Load(place), storage),
            Act::Leave(to) => self.go(to, storage),
            Act::Start(Start::Tutorial(_)) if *m.page() != Page::StartOver && saves::only_in_autosave(m.files()).is_some() => {
                m.pages.push(Page::StartOver);
            }
            Act::Start(start) => self.start(start.seeded(storage.now() as u32)),
            Act::KeepAndStart(slot) => {
                let kept = storage.read(&Place::Auto.file()).is_some_and(|text| storage.write(&Place::Slot(slot).file(), &text));
                if kept {
                    self.start(Start::Tutorial(0).seeded(storage.now() as u32));
                } else {
                    self.refuse("Could not copy the autosave. Is the disk full?".into());
                }
            }
            Act::Opening => {
                if !playing {
                    self.replay_opening(storage.now() as u32);
                }
            }
            Act::Type(c) => {
                if m.typing() && !c.is_control() && m.name.chars().count() < NAME_LENGTH {
                    m.name.push(c);
                }
            }
            Act::Erase => {
                m.name.pop();
            }
            Act::Turn(tab) => {
                m.listening = None;
                if let Some(page) = m.pages.last_mut() {
                    *page = Page::Settings(tab);
                }
            }
            Act::Set(dial, by) => {
                dial.turn(&mut self.settings, by, &self.resolutions);
                self.settings.write(storage);
                // for the volumes, a sound to judge them by
                self.sound.play(Cue::Pick, None);
            }
            Act::Reset(tab) => {
                m.listening = None;
                for d in tab.dials(self.desktop) {
                    d.reset(&mut self.settings);
                }
                if tab == Tab::Controls {
                    self.settings.keys = Default::default();
                }
                self.settings.write(storage);
            }
            Act::Listen(b) => m.listening = if m.listening == Some(b) { None } else { Some(b) },
            Act::Press(code) => {
                let key = Key::named(&code);
                let Some(b) = m.listening.filter(|_| code == ESCAPE || code == CLEAR || key.is_some()) else { return };
                m.listening = None;
                if code != ESCAPE {
                    self.settings.keys.set(b, key);
                    self.settings.write(storage);
                    self.sound.play(Cue::Pick, None);
                }
            }
            Act::Accept => {
                if let Page::Name(slot) = *m.page() {
                    self.act_menu(Act::SaveTo(slot), storage);
                }
            }
        }
    }

    /// Away from the game being played. A company saves itself first; if it can't, or a sandbox has something
    /// to lose, the player decides. Loading never writes the autosave: it may be what they want back.
    fn leave(&mut self, to: Away, storage: &mut dyn Storage) {
        let playing = self.menu.as_ref().is_some_and(|m| m.home == Home::Pause);
        let at_stake = playing && self.unsaved_ticks() > HARDLY_PLAYED * 20;
        let saved = playing && !matches!(to, Away::Load(_)) && self.autosave(storage);
        if at_stake && !saved {
            if let Some(m) = &mut self.menu {
                m.pages.push(Page::Leaving(to));
            }
        } else {
            self.go(to, storage);
        }
    }

    fn go(&mut self, to: Away, storage: &mut dyn Storage) {
        match to {
            Away::Title => self.replace(Game::title(), None),
            Away::Quit => self.quit = true,
            Away::Load(place) => self.load(place, storage),
        }
    }

    /// Write the game to a place. Says how it went.
    fn keep(&mut self, place: Place, storage: &mut dyn Storage) -> bool {
        let now = storage.now();
        if self.company.id == 0 {
            self.company.id = now.max(1);
        }
        let p = &self.player;
        let head = Head {
            name: self.company.name.clone(),
            company: self.company.id,
            saved_at: now,
            player: Some([p.feet.x, p.feet.y, p.feet.z, p.yaw, p.pitch]),
            hotbar: self.hotbar()[1..].iter().map(|s| s.map(|ty| ty.key().to_string())).collect(),
            ..Head::of(&mut self.sim)
        };
        let ok = storage.write(&place.file(), &saves::write(&head, &self.sim));
        if ok {
            self.company.saved = head.tick;
        }
        let what = match (place, ok) {
            (Place::Slot(n), true) => format!("{} saved in slot {n}.", head.name),
            (Place::Slot(_), false) => "Could not save the game. Is the disk full?".into(),
            (Place::Auto, true) => "Autosaved.".into(),
            (Place::Auto, false) => "Could not autosave. Is the disk full?".into(),
        };
        if ok { self.say(what) } else { self.refuse(what) }
        ok
    }

    /// Only companies save themselves: a look at a sandbox must not write over one.
    fn autosave(&mut self, storage: &mut dyn Storage) -> bool {
        if !saves_itself(self) || self.frozen || self.at_title() {
            return false;
        }
        self.company.since = 0.0;
        self.unsaved_ticks() == 0 || self.keep(Place::Auto, storage)
    }

    /// Count the time played towards the next autosave.
    pub(crate) fn autosave_in_time(&mut self, dt: f32, storage: &mut dyn Storage) {
        self.company.since += dt;
        if self.company.since >= AUTOSAVE_SECONDS {
            self.company.since = 0.0;
            self.autosave(storage);
        }
    }

    /// The window is closing: keep what a company did since its last save.
    pub fn closing(&mut self, storage: &mut dyn Storage) {
        self.autosave(storage);
    }

    /// The save key: again in the slot this game is kept in, or ask which.
    pub(crate) fn quick_save(&mut self, storage: &mut dyn Storage) {
        match self.company.slot {
            Some(n) => {
                self.keep(Place::Slot(n), storage);
            }
            None => self.pause_at(Some(Page::Save)),
        }
    }

    fn load(&mut self, place: Place, storage: &dyn Storage) {
        let loaded = match saves::load(storage, place) {
            None => return self.refuse(format!("{} is empty.", place.title())),
            Some(Err(why)) => return self.refuse(format!("Could not load the save. {why}")),
            Some(Ok(l)) => l,
        };
        let say = format!("{} loaded.", loaded.head.name);
        let mut next = Game::with_sim(loaded.sim);
        next.restore(&loaded.head);
        next.company = Company {
            name: loaded.head.name.clone(),
            id: loaded.head.company,
            slot: match place {
                Place::Slot(n) => Some(n),
                Place::Auto => None,
            },
            saved: next.sim.state().tick,
            since: 0.0,
            ready_made: false,
        };
        self.replace(next, Some(say));
    }
}
