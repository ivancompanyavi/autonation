//! A restless player for the soak tests: walks, jumps from place to place, builds, lays belts, takes things
//! down, opens every window and presses whatever button is on screen, without a plan and without a pause.
//! It plays through `Input` as a person does, except that it needn't walk: it jumps to the viewpoints of
//! `capture` and opens the panel of a machine anywhere. The same seed does the same things in the same game.
//!
//! `tests/soak.rs` lets it loose headless; the desktop game does with `--soak=<seconds>`
//! (`crates/game3d/tools/soak.sh`).

use autonation_sim::EntityType;
use autonation_sim::tutorial::is_unlocked;
use glam::Vec2;

use crate::build_menu::menu_order;
use crate::capture::{VIEWPOINTS, apply_viewpoint};
use crate::crowd::Who;
use crate::game::{Command, Game, Input, Panel, View};
use crate::gear::Gear;
use crate::hud::{Button, Hud};
use crate::menu::{Act, Away, Block, Page};
use crate::row;
use crate::scene;
use crate::talk;

/// The scenarios (`Start::from_name`) that a soak test plays: all of them.
pub const SCENARIOS: [&str; 14] = ["tutorial", "sandbox", "sample", "garage", "seed", "products", "company", "halls", "after-ipo", "junctions", "test-map", "agency-asks", "agency", "agency-line"];

pub struct Soak {
    seed: u64,
    doing: Doing,
    /// seconds left of it
    left: f32,
    /// things done so far
    pub deeds: usize,
}

#[derive(Clone, Copy, PartialEq)]
enum Doing {
    Walk { wish: Vec2, turn: Vec2, sprint: bool },
    /// put down what is in hand: look around for a place where it fits, click
    Build { turn: f32, clicked: bool },
    /// hold the button and look around: lays a run of belts, or sweeps up what is in the way
    Drag { turn: Vec2, begun: bool },
    /// stand and watch
    Rest,
}

/// Mouse movement (pixels a second) that turns the head at a brisk pace.
const BRISK: f32 = 500.0;

impl Soak {
    pub fn new(seed: u64) -> Soak {
        Soak { seed: seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1, doing: Doing::Rest, left: 0.0, deeds: 0 }
    }

    fn roll(&mut self) -> u64 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        self.seed.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 16
    }

    fn below(&mut self, n: usize) -> usize {
        (self.roll() % n.max(1) as u64) as usize
    }

    /// -1..1
    fn swing(&mut self) -> f32 {
        self.below(2001) as f32 / 1000.0 - 1.0
    }

    /// The next frame's input. `shown` is what is on screen now.
    pub fn play(&mut self, g: &mut Game, shown: &Hud, dt: f32) -> Input {
        let mut input = Input { dt, pointer_locked: g.view == View::Walk && !g.covered(), ..Input::default() };
        self.left -= dt;
        if self.left <= 0.0 {
            self.deeds += 1;
            input.commands = self.decide(g, shown);
        }
        match &mut self.doing {
            Doing::Walk { wish, turn, sprint } => {
                input.wish = *wish;
                input.mouse = *turn * dt;
                input.sprint = *sprint;
            }
            Doing::Build { turn, clicked } => {
                let fits = scene::hologram(g).is_some_and(|h| h.ok);
                // no place found: click all the same, a refusal must not break anything either
                let click = !*clicked && (fits || self.left <= dt);
                input.primary_pressed = click;
                input.primary_held = click;
                *clicked |= click;
                input.mouse.x = if *clicked { 0.0 } else { *turn * dt };
            }
            Doing::Drag { turn, begun } => {
                input.primary_pressed = !*begun;
                input.primary_held = self.left > dt;
                input.mouse = *turn * dt;
                *begun = true;
            }
            Doing::Rest => {}
        }
        if self.roll() % 40 == 0 {
            input.jump = true;
        }
        if g.view == View::Overhead {
            input.turn = input.wish.x;
            input.wheel = if self.roll() % 4 == 0 { self.swing().signum() } else { 0.0 };
            // with the drone it builds from up there too
            input.pointer = Some((Vec2::new(self.swing(), self.swing()), 16.0 / 9.0));
            input.primary_pressed = self.roll() % 12 == 0;
        }
        input
    }

    /// What to do next, and the keys and buttons pressed on the way.
    fn decide(&mut self, g: &mut Game, shown: &Hud) -> Vec<Command> {
        self.doing = Doing::Rest;
        self.left = 0.3;
        // nobody watches a paused or slow game for long
        if g.speed < 2 && self.below(3) == 0 {
            return vec![Command::Faster];
        }
        // a menu: a name gets some letters, the rest is buttons
        if let Some(menu) = &g.menu {
            if menu.typing() && self.below(2) == 0 {
                return ['a', 'I', ' ', '4', 'ñ', '"'].map(|c| Command::Menu(Act::Type(c))).to_vec();
            }
            return match self.below(4) {
                0 => vec![Command::Close],
                _ => self.press(shown).into_iter().collect(),
            };
        }
        // a window is open: press things in it, then close it
        if g.panel.is_some() {
            return match self.below(5) {
                0 => vec![Command::Close],
                1 => vec![Command::Slot(self.below(11))],
                _ => self.press(shown).into_iter().collect(),
            };
        }
        // the map is a detour
        if g.view == View::Overhead {
            self.doing = self.stroll();
            self.left = 1.0;
            return match self.below(4) {
                0 => vec![Command::OtherStorey],
                1 | 2 => vec![Command::ToggleView],
                _ => Vec::new(),
            };
        }
        match self.below(20) {
            0..=5 => {
                self.doing = self.stroll();
                self.left = 1.0 + self.swing().abs() * 2.0;
                Vec::new()
            }
            // somewhere else on the campus; a new company only has its Garage
            6 if !g.sim.state().campaign => {
                let view = g.view;
                let place = VIEWPOINTS[self.below(VIEWPOINTS.len())];
                if !place.starts_with("map") {
                    apply_viewpoint(g, place);
                    g.view = view;
                }
                Vec::new()
            }
            6..=10 => {
                // mostly what is open; now and then something that isn't yet
                let mut all = menu_order();
                if self.below(5) > 0 {
                    all.retain(|&ty| is_unlocked(g.sim.state(), ty));
                }
                let ty = all[self.below(all.len())];
                g.player.pitch = -0.15 - self.swing().abs() * 0.5;
                self.doing = if matches!(ty, EntityType::Machine(_)) { Doing::Build { turn: self.swing() * BRISK, clicked: false } } else { self.drag() };
                self.left = if matches!(ty, EntityType::Machine(_)) { 1.5 } else { 1.0 };
                let mut keys = vec![Command::Hold(ty)];
                keys.extend(std::iter::repeat_n(Command::Rotate, self.below(4)));
                keys
            }
            11 => {
                g.player.pitch = -0.3;
                self.doing = self.drag();
                self.left = 1.0;
                if g.dismantling { Vec::new() } else { vec![Command::ToggleDismantle] }
            }
            // copies what it sees and lays it somewhere
            12 if self.below(2) == 0 => {
                g.player.pitch = -0.35;
                self.doing = Doing::Build { turn: self.swing() * BRISK, clicked: false };
                self.left = 1.0;
                if g.copier.is_some() { vec![Command::Rotate] } else { vec![Command::Use(Gear::CopyMachine)] }
            }
            12 => vec![Command::Undo],
            13 | 14 => {
                let window = [Command::ToggleBuildMenu, Command::ToggleResearch, Command::ToggleClients, Command::ToggleGlossary, Command::Interact, Command::Use(Gear::Laptop), Command::Use(Gear::CompanyCar)][self.below(7)].clone();
                vec![Command::Slot(0), window]
            }
            // the panel of any machine, near or far
            15 => {
                let machines: Vec<u32> = g.sim.state().entities.values().filter_map(|e| e.as_machine().map(|m| m.id)).collect();
                if !machines.is_empty() {
                    g.panel = Some(Panel::Machine(machines[self.below(machines.len())]));
                }
                Vec::new()
            }
            // a word with whoever is about, near or far
            16 if self.below(2) == 0 => {
                let everybody: Vec<Who> = [Who::Founder(0), Who::Founder(1)].into_iter().chain((0..row::people_count()).map(Who::Passer)).collect();
                talk::meet(g, everybody[self.below(everybody.len())]);
                Vec::new()
            }
            16 => vec![Command::ToggleView],
            // mostly saves: a load takes back what was built since
            17 => vec![if self.below(4) == 0 { Command::Load } else { Command::Save }],
            _ => {
                use Command as C;
                let keys = [
                    C::Upgrade, C::Automate, C::ClearJam, C::Rotate, C::NextSlot, C::PrevSlot, C::Close, C::ToggleKeys, C::ToggleFrames,
                    C::Slower, C::Faster, C::Pause, C::ToggleMute, C::Louder, C::Softer, C::Train, C::Use(Gear::Scooter), C::Pitch, C::SkipTutorial,
                ];
                vec![keys[self.below(keys.len())].clone()]
            }
        }
    }

    fn stroll(&mut self) -> Doing {
        Doing::Walk {
            wish: Vec2::new(self.swing() * 0.5, 1.0),
            turn: Vec2::new(self.swing() * BRISK, self.swing() * BRISK * 0.1),
            sprint: self.below(2) == 0,
        }
    }

    fn drag(&mut self) -> Doing {
        Doing::Drag { turn: Vec2::new(self.swing() * BRISK, 0.0), begun: false }
    }

    /// One of the buttons of the open window or menu. Not those that leave this game for another one.
    fn press(&mut self, shown: &Hud) -> Option<Command> {
        let live = |b: &Button| b.enabled.then(|| b.command.clone());
        let mut all: Vec<Command> = shown.research.iter().flatten().chain(shown.list.iter().flat_map(|l| &l.1)).flat_map(|s| &s.buttons).filter_map(live).collect();
        if let Some(m) = &shown.machine {
            all.extend(m.buttons.iter().chain(m.people.iter().chain(&m.choice).flat_map(|c| &c.buttons)).filter_map(live));
        }
        if let Some(c) = &shown.conversation {
            all.extend(c.replies.iter().filter_map(live));
        }
        if let Some(m) = &shown.build_menu {
            let entries = m.columns.iter().flat_map(|c| &c.entries);
            all.extend(entries.flat_map(|e| [Command::Hover(e.ty), e.command.clone()]));
        }
        if let Some(b) = &shown.glossary {
            let pages = b.list.iter().chain(&b.page.groups).flat_map(|s| &s.entries).filter_map(|e| e.to.map(Command::Read));
            all.extend(pages.chain(b.page.build.iter().filter_map(live)));
        }
        if let Some(m) = &shown.menu {
            let listed = m.blocks.iter().filter_map(|b| if let Block::Buttons(b) = b { Some(&b.buttons) } else { None });
            all.extend(listed.flatten().chain(&m.back).filter_map(live));
        }
        all.retain(|c| !leaves(c));
        let i = self.below(all.len());
        all.into_iter().nth(i)
    }
}

/// Does it end this game, for another one or for the title screen? A save may be loaded.
fn leaves(c: &Command) -> bool {
    let away = |a: &Away| matches!(a, Away::Title | Away::Quit);
    match c {
        Command::Start(_) => true,
        Command::Menu(Act::Start(_) | Act::KeepAndStart(_) | Act::Open(Page::New | Page::StartOver)) => true,
        Command::Menu(Act::Leave(a) | Act::Open(Page::Leaving(a))) => away(a),
        _ => false,
    }
}
