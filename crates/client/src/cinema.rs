//! The opening: how the company began, in six scenes, before the first game (Design doc, "Story and opening"). The
//! founder packs up the old office, finds Project Aurora on the last laptop and presses the key himself; some
//! weeks later there is a sign over a garage. This has all of it as data: the shots (`SHOTS`: where the camera goes,
//! what is said, what is heard), what is on the laptop's screen, how the stage is lit and how its parts move. The
//! adapter (`crates/game3d/src/cinema.rs`) only draws it.
//!
//! To change it: a shot is one entry of `SHOTS`, and its name is a viewpoint for pictures (`capture.rs`). Places in the
//! office are in its own frame, from the middle of its window: x to the right as one looks out, y up, z into the room
//! (`in_office`). The office and what is on its desk are made in `crates/game3d/models/opening.py`.
//!
//! The sim stands still meanwhile, but the street goes on: `Game::alpha` runs with the scene's own clock.

use std::f32::consts::PI;

use glam::{Quat, Vec2, Vec3};

use crate::game::{Command, Game, Input, Start};
use crate::hud::KeyHint;
use crate::keys::Bind;
use crate::models::Placed;
use crate::people::{self, Figure, smooth};
use crate::room;
use crate::row;
use crate::saves;
use crate::sound::Cue;

// ------------------------------------------------------------------ the stage

pub const OFFICE: &str = "models/opening_office.gltf";
pub const LAPTOPS: &str = "models/opening_laptops.gltf";
/// The laptop that was not wiped, in the Garage.
pub const AURORA: &str = "models/opening_aurora.gltf";
/// Over the Garage's south gate.
pub const SIGN: &str = "models/opening_sign.gltf";

/// The old office is up in the town, with the towers before its window, turned so that the evening sun comes in past
/// them. Nothing of it is there but for the opening.
pub const OFFICE_AT: (Vec3, f32) = (Vec3::new(-128.0, 92.0, -128.0), 0.4);
/// The room itself, corner to corner in its own frame.
pub const OFFICE_ROOM: (Vec3, Vec3) = (Vec3::new(-4.5, 0.0, 0.0), Vec3::new(4.5, 2.9, 7.0));

/// A place in the office, in the world.
pub fn in_office(p: Vec3) -> Vec3 {
    OFFICE_AT.0 + Quat::from_rotation_y(OFFICE_AT.1) * p
}

const DESK: f32 = 0.74;
/// The third laptop: the middle of its screen, how far it leans back (radians), and the screen's size.
const SCREEN_AT: Vec3 = Vec3::new(0.62, 0.8725, 1.1315);
const LEAN: f32 = 0.244_35;
pub const SCREEN: Vec2 = Vec2::new(0.312, 0.195);

/// The founder stands at the desk with the box, his back to the window: nobody sees his face, it is the player's.
pub const FOUNDER_AT: (Vec3, f32) = (Vec3::new(-1.75, 0.0, 1.98), PI);

/// Light that a laptop throws on what is in front of it.
#[derive(Clone, Copy, Debug)]
pub struct Glow {
    pub at: Vec3,
    pub rgb: [f32; 3],
    pub lumens: f32,
    pub reach: f32,
}

/// Of the two that are being emptied, in the office's frame.
pub const GLOWS: [Glow; 2] = [glow(-0.62), glow(0.0)];

const fn glow(x: f32) -> Glow {
    Glow { at: Vec3::new(x, DESK + 0.42, 1.80), rgb: [0.45, 0.70, 1.0], lumens: 900.0, reach: 3.0 }
}

/// How a part of the stage is now, against where it was made.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pose {
    pub shown: bool,
    /// how much of its width there is, from its left end
    pub width: f32,
    pub shift: Vec3,
    pub turn: Quat,
}

impl Pose {
    const STILL: Pose = Pose { shown: true, width: 1.0, shift: Vec3::ZERO, turn: Quat::IDENTITY };

    fn seen(shown: bool) -> Pose {
        Pose { shown, ..Pose::STILL }
    }
}

// ------------------------------------------------------------------ the shots

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Set {
    /// the old office, at sunset
    Office,
    /// the campus as it is, in the morning
    Campus,
}

/// What the laptop's screen shows while it fills the picture.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Monitor {
    Folder,
    Readme,
    Choice,
    Hello,
}

/// Something said or written under the picture, from one second of the shot to another.
#[derive(Clone, Copy, Debug)]
pub struct Line {
    pub from: f32,
    pub to: f32,
    pub who: &'static str,
    pub text: &'static str,
}

/// Where the camera is and what it looks at.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Eye(Vec3, Vec3);

#[derive(Clone, Copy, Debug)]
pub struct Shot {
    /// its viewpoint for pictures
    pub name: &'static str,
    pub set: Set,
    /// seconds
    pub lasts: f32,
    path: (Eye, Eye),
    /// how much one sees from top to bottom, in degrees
    fov: f32,
    /// the camera is before the third laptop, and this is on it
    pub monitor: Option<Monitor>,
    pub lines: &'static [Line],
    pub cues: &'static [(f32, Cue)],
    /// seconds in which the picture comes out of the dark, and goes back into it
    fades: (f32, f32),
    /// only where Runway Row is
    street: bool,
}

const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

const fn line(from: f32, to: f32, who: &'static str, text: &'static str) -> Line {
    Line { from, to, who, text }
}

const NOWHERE: Eye = Eye(Vec3::ZERO, Vec3::ZERO);
const BASE: Shot =
    Shot { name: "", set: Set::Office, lasts: 0.0, path: (NOWHERE, NOWHERE), fov: 40.0, monitor: None, lines: &[], cues: &[], fades: (0.0, 0.0), street: false };

const LANDLORD: &str = "Voicemail, Vacant & Sons";
pub const VOICE: &str = "Aurora";

pub const SHOTS: [Shot; 11] = [
    // 1. The old office, from outside its window and then over his shoulder.
    Shot {
        name: "opening-office",
        lasts: 10.0,
        path: (Eye(v(0.7, 1.75, -5.0), v(0.1, 1.5, 1.0)), Eye(v(-0.5, 1.62, -3.0), v(-0.9, 1.35, 2.0))),
        fov: 44.0,
        lines: &[line(2.6, 5.4, LANDLORD, "You have one new message."), line(5.8, 9.4, LANDLORD, "Hello. The lease of your office ended on Friday.")],
        cues: &[(1.7, Cue::Beep), (5.6, Cue::Voicemail)],
        fades: (2.4, 0.0),
        ..BASE
    },
    Shot {
        name: "opening-packing",
        lasts: 9.5,
        path: (Eye(v(-3.25, 1.78, 0.75), v(-1.45, 1.0, 2.9)), Eye(v(-3.0, 1.66, 0.95), v(-1.45, 1.0, 2.8))),
        lines: &[line(0.2, 2.8, LANDLORD, "We need the keys by tomorrow."), line(3.0, 6.4, LANDLORD, "And please leave the chairs. The chairs are ours.")],
        cues: &[(0.0, Cue::Voicemail), (6.7, Cue::BoxPacked)],
        fov: 46.0,
        ..BASE
    },
    // 2. Three laptops, two of them nearly empty.
    Shot {
        name: "opening-laptops",
        lasts: 8.0,
        path: (Eye(v(-0.15, 1.36, 3.0), v(0.0, 0.95, 1.2)), Eye(v(0.3, 1.18, 2.2), v(0.2, 0.88, 1.2))),
        ..BASE
    },
    // 3. The third one was the architect's.
    Shot {
        name: "opening-note",
        lasts: 3.6,
        path: (Eye(v(0.62, 1.30, 1.72), v(0.62, 0.76, 1.29)), Eye(v(0.62, 1.20, 1.64), v(0.62, 0.76, 1.29))),
        cues: &[(3.1, Cue::LidOpens)],
        ..BASE
    },
    Shot { name: "opening-folder", lasts: 5.0, monitor: Some(Monitor::Folder), cues: &[(4.0, Cue::Click), (4.2, Cue::Click)], fades: (0.5, 0.0), ..BASE },
    Shot { name: "opening-readme", lasts: 20.0, monitor: Some(Monitor::Readme), cues: &[(19.7, Cue::Click)], ..BASE },
    // 4. The player's first key.
    Shot { name: "opening-choice", lasts: CHOICE_READY, monitor: Some(Monitor::Choice), ..BASE },
    // 5. Hello.
    Shot { name: "opening-hello", lasts: 10.0, monitor: Some(Monitor::Hello), cues: &[(0.1, Cue::Storm), (HELLO_AT, Cue::Hello)], fades: (0.0, 1.0), ..BASE },
    // 6. Some weeks later.
    Shot {
        name: "opening-sign",
        set: Set::Campus,
        lasts: 8.5,
        path: (Eye(v(50.6, 1.5, 63.0), v(48.6, 5.6, 45.0)), Eye(v(48.6, 1.7, 56.5), v(48.0, 5.6, 45.0))),
        fov: 50.0,
        lines: &[line(0.8, 3.8, "", "Some weeks later"), line(4.6, 8.3, VOICE, "WE HAVE A SIGN. WE ARE A COMPANY.")],
        cues: &[(0.2, Cue::Morning), (1.2, Cue::Shutter)],
        fades: (1.2, 0.0),
        ..BASE
    },
    Shot {
        name: "opening-row",
        set: Set::Campus,
        lasts: 7.5,
        path: (Eye(v(-33.0, 3.4, 94.6), v(-60.0, 2.6, 92.6)), Eye(v(-40.0, 2.2, 94.2), v(-66.0, 2.2, 92.4))),
        fov: 52.0,
        lines: &[line(0.6, 7.2, VOICE, "FIRST CLIENT. THEY WANT ARTIFICIAL INTELLIGENCE.")],
        street: true,
        ..BASE
    },
    // From the laptop on the lounge's table back to where the game begins (`path_of`).
    Shot {
        name: "opening-garage",
        set: Set::Campus,
        lasts: 9.5,
        lines: &[line(0.6, 3.8, VOICE, "WE HAVE: ONE (1) LAPTOP."), line(4.4, 9.2, VOICE, "SOLUTION: HIRE HUMANS.")],
        ..BASE
    },
];

/// Seconds into the choice after which the pointer has stopped and the key to press shows.
const CHOICE_READY: f32 = 5.0;
/// Seconds into the hello at which the storm is over and the one line begins.
const HELLO_AT: f32 = 5.0;
/// The company has its laptop on the lounge's table: where it stands in the Garage.
pub const AURORA_AT: (Vec3, f32) = (Vec3::new(39.78, 0.425, -1.91), PI - 0.2);

/// What comes after.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum After {
    /// the game it was the opening of
    Play,
    /// back to the title it was asked for from
    Title,
}

/// The opening, while it plays.
#[derive(Clone, Debug)]
pub struct Scene {
    shot: usize,
    /// seconds into the shot, and since the beginning
    at: f32,
    clock: f32,
    /// this is a shot's first frame
    cut: bool,
    after: After,
    /// width over height of the player's screen
    aspect: f32,
    /// what the game says once it begins
    say: Option<String>,
}

impl Scene {
    fn new(after: After) -> Scene {
        Scene { shot: 0, at: 0.0, clock: 0.0, cut: true, after, aspect: 16.0 / 9.0, say: None }
    }

    pub fn shot(&self) -> &'static Shot {
        &SHOTS[self.shot]
    }

    /// Seconds into the shot.
    pub fn at(&self) -> f32 {
        self.at
    }

    pub fn clock(&self) -> f32 {
        self.clock
    }

    pub fn cut(&self) -> bool {
        self.cut
    }

    /// The picture stands still until the player presses the key.
    pub fn waits(&self) -> bool {
        self.shot().monitor == Some(Monitor::Choice) && self.at >= CHOICE_READY
    }

    fn share(&self) -> f32 {
        smooth(self.at / self.shot().lasts)
    }

    pub fn camera(&self) -> (Vec3, Quat) {
        let shot = self.shot();
        if shot.monitor.is_some() {
            let out = Vec3::new(0.0, LEAN.sin(), LEAN.cos());
            let eye = SCREEN_AT + out * (SCREEN.y / self.monitor_height() / 2.0 / (shot.fov.to_radians() / 2.0).tan());
            return (in_office(eye), Quat::from_rotation_y(OFFICE_AT.1) * Quat::from_rotation_x(-LEAN));
        }
        let s = self.share();
        if shot.name == "opening-garage" {
            return garage(s);
        }
        let (a, b) = shot.path;
        let (eye, target) = (a.0.lerp(b.0, s), a.1.lerp(b.1, s));
        let place = |p| if shot.set == Set::Office { in_office(p) } else { p };
        let (eye, target) = (place(eye), place(target));
        (eye, looking(target - eye))
    }

    /// Ends as the player will see.
    pub fn fov(&self, own: f32) -> f32 {
        if self.shot().name == "opening-garage" { 38.0 + (own - 38.0) * self.share() } else { self.shot().fov }
    }

    /// How much of the picture's height the laptop's screen takes: it has to fit in its width too.
    fn monitor_height(&self) -> f32 {
        (1.0 - 2.0 * BARS - 0.02).min(0.94 * self.aspect * SCREEN.y / SCREEN.x)
    }
}

/// The way the camera looks, with no roll.
fn looking(dir: Vec3) -> Quat {
    let yaw = (-dir.x).atan2(-dir.z);
    let pitch = dir.y.atan2(Vec2::new(dir.x, dir.z).length());
    crate::player::rotation(yaw, pitch)
}

/// From the laptop on the table to the player's own eyes.
fn garage(share: f32) -> (Vec3, Quat) {
    let (feet, yaw, pitch) = room::WELCOME;
    let home = (crate::player::Player::at(feet, yaw, pitch).eye(), crate::player::rotation(yaw, pitch));
    let face = AURORA_AT.0 + Vec3::Y * 0.13;
    let near = face + Vec3::new(0.10, 0.12, 0.72);
    // first a moment at the table, then back and up
    let s = smooth((share - 0.10) / 0.90);
    let eye = near.lerp(home.0, s) + Vec3::Y * 0.5 * (s * PI).sin();
    let turned = looking(face - eye).slerp(home.1, smooth(s * 1.15 - 0.1));
    (eye, if s >= 1.0 { home.1 } else { turned })
}

// ------------------------------------------------------------------ playing it

/// Not everywhere is there a street.
fn plays(shot: &Shot) -> bool {
    !shot.street || row::OPEN
}

impl Game {
    /// A new company begins with how it came about.
    pub(crate) fn open_with_the_opening(&mut self, say: String) {
        self.scene = Some(Scene { say: Some(say), ..Scene::new(After::Play) });
    }

    /// The opening once more, from the title. It belongs to a company that nobody plays and that is not kept.
    pub(crate) fn replay_opening(&mut self, seed: u32) {
        let mut g = Game::new(Start::Tutorial(seed));
        g.company.ready_made = true;
        g.scene = Some(Scene::new(After::Title));
        self.replace(g, None);
    }

    /// Show one moment of it (for pictures): of the shot `name`, or `name@seconds` into it. False if there is no such
    /// shot. It goes on from there once the game is not frozen.
    pub fn hold_opening(&mut self, name: &str) -> bool {
        let (name, moment) = name.split_once('@').map_or((name, None), |(n, at)| (n, at.parse::<f32>().ok()));
        let Some(shot) = SHOTS.iter().position(|s| s.name == name) else { return false };
        let s = &SHOTS[shot];
        let share = if s.monitor == Some(Monitor::Choice) { 1.0 } else { 0.62 };
        let at = moment.unwrap_or(s.lasts * share).min(s.lasts);
        let clock = SHOTS[..shot].iter().map(|s| s.lasts).sum::<f32>() + at;
        self.scene = Some(Scene { shot, at, clock, ..Scene::new(After::Play) });
        true
    }
}

/// One frame of it.
pub(crate) fn frame(g: &mut Game, input: &Input) {
    let Some(s) = &mut g.scene else { return };
    if input.aspect > 0.0 {
        s.aspect = input.aspect;
    }
    let pressed = input.primary_pressed || input.commands.iter().any(|c| matches!(c, Command::Interact));
    if input.commands.iter().any(|c| matches!(c, Command::Close | Command::OpenMenu | Command::SkipScene)) {
        return end(g);
    }
    if g.frozen {
        return;
    }
    // a slow frame, such as the first one, must not jump over what is said
    let dt = input.dt.min(0.1);
    let before = if s.cut { -1.0 } else { s.at };
    s.cut = false;
    s.clock += dt;
    let mut heard: Vec<Cue> = Vec::new();
    if s.waits() {
        if !pressed {
            return;
        }
        heard.push(Cue::Click);
        next(s);
    } else {
        s.at += dt;
        heard.extend(s.shot().cues.iter().filter(|c| before < c.0 && c.0 <= s.at).map(|c| c.1));
        if s.at >= s.shot().lasts && !s.waits() && !next(s) {
            return end(g);
        }
    }
    for cue in heard {
        g.sound.play(cue, None);
    }
}

/// Cut to the next shot. False when that was the last one.
fn next(s: &mut Scene) -> bool {
    let Some(shot) = (s.shot + 1..SHOTS.len()).find(|&i| plays(&SHOTS[i])) else { return false };
    (s.shot, s.at, s.cut) = (shot, 0.0, true);
    true
}

fn end(g: &mut Game) {
    let Some(s) = g.scene.take() else { return };
    match s.after {
        After::Play => {
            if let Some(text) = s.say {
                g.say(text);
            }
        }
        After::Title => g.replace(Game::title(), None),
    }
}

// ------------------------------------------------------------------ what moves

/// The frame he looks at once more before it goes into the box: where it is in his own frame, how far it leans back.
fn keepsake(at: f32) -> (Vec3, f32) {
    let down = smooth((at - 4.2) / 2.4);
    let over = Vec3::new(0.0, 1.27, -0.37).lerp(Vec3::new(0.0, 1.20, -0.43), smooth(down * 2.0));
    (over.lerp(Vec3::new(0.0, 1.005, -0.43), smooth(down * 2.0 - 1.0)), 0.5 * (1.0 - down))
}

/// The founder at his box, while he is there.
pub fn founder(g: &Game) -> Option<Figure> {
    let s = g.scene.as_ref().filter(|s| s.shot().set == Set::Office)?;
    // from outside, he has it in his hands already
    let at = if s.shot().name == "opening-packing" { s.at } else { 0.0 };
    let (frame, lean) = keepsake(at);
    // he lets go of it, and stands there
    let done = smooth((at - 7.0) / 1.2);
    Some(people::holding(frame, lean, s.clock).blend(&people::resting_hands(Vec3::new(0.0, 1.03, -0.36), s.clock), done))
}

/// A moving part of the stage or of the sign, by its name.
pub fn pose(name: &str, g: &Game) -> Pose {
    if let Some(k) = name.strip_prefix("move_name_") {
        return Pose::seen(k.parse() == Ok(saves::name_number(&g.company.name)));
    }
    let Some(s) = g.scene.as_ref() else { return Pose::STILL };
    let index = |name: &str| SHOTS.iter().position(|s| s.name == name).unwrap_or(0);
    let opened = s.shot >= index("opening-folder");
    match name {
        "move_shut" => Pose::seen(!opened),
        "move_open" => Pose::seen(opened),
        // they fill at their own pace, and are never done
        "move_bar_1" => Pose { width: (0.35 + s.clock * 0.012).min(0.97), ..Pose::STILL },
        "move_bar_2" => Pose { width: (0.12 + s.clock * 0.016).min(0.94), ..Pose::STILL },
        "move_frame" => {
            let at = if s.shot().name == "opening-packing" { s.at } else { 0.0 };
            let (p, lean) = keepsake(at);
            let turn = Quat::from_rotation_y(FOUNDER_AT.1);
            Pose { shift: FOUNDER_AT.0 + turn * p, turn: turn * Quat::from_rotation_x(-lean), ..Pose::STILL }
        }
        _ => Pose::STILL,
    }
}

/// The shutter of the south gate, on its way up: where it hangs and how far up it is (metres).
pub fn shutter(g: &Game) -> Option<(Placed, f32)> {
    let s = g.scene.as_ref().filter(|s| s.shot().name == "opening-sign")?;
    let up = smooth((s.at - 1.4) / 4.4);
    Some((room::south_gate(), up * room::GATE_HEIGHT)).filter(|_| up < 1.0)
}

// ------------------------------------------------------------------ how it is lit

/// The light of the old office: a low sun, and what comes from the sky.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Evening {
    /// the way the sunlight goes
    pub sun: Vec3,
    pub lux: f32,
    pub rgb: [f32; 3],
    /// where there is no real air to redden the sky (the web): its colour, and the light from everywhere
    pub sky: [f32; 3],
    pub ambient: f32,
    /// how bright the clouds are, against a day's
    pub clouds: [f32; 3],
    /// what comes from above, from the sides and from below, in thousands of cd/m2: in the town, and in the room
    pub town: [[f32; 3]; 3],
    pub room: [[f32; 3]; 3],
    /// how much brighter the picture is made, in stops
    pub exposure: f32,
    /// dust in the air of the room, for the sun to be seen in
    pub dust: f32,
}

/// The light there is now, when it is not the day's.
pub fn evening(g: &Game) -> Option<Evening> {
    let s = g.scene.as_ref().filter(|s| s.shot().set == Set::Office)?;
    // from outside, the front of the building is in the sun
    let outside = s.shot().path.0.0.z < 0.0;
    Some(Evening {
        sun: (Quat::from_rotation_y(OFFICE_AT.1) * Vec3::new(-0.5, -0.2, 1.0)).normalize(),
        lux: 16_000.0,
        rgb: [1.0, 0.56, 0.28],
        sky: [0.86, 0.55, 0.42],
        ambient: 90.0,
        clouds: [1.5, 0.75, 0.55],
        town: [[0.34, 0.30, 0.42], [0.42, 0.30, 0.28], [0.20, 0.15, 0.13]],
        room: [[0.52, 0.43, 0.42], [0.60, 0.46, 0.42], [0.46, 0.33, 0.26]],
        exposure: if outside { -0.2 } else { 0.9 },
        dust: 0.008,
    })
}

// ------------------------------------------------------------------ what is on the picture

/// Black bars over and under the picture: each this share of its height.
pub const BARS: f32 = 0.09;

/// What is drawn over the world while the opening plays.
#[derive(Clone, PartialEq, Debug)]
pub struct Shown {
    /// who says it (nobody: it is only written) and what
    pub line: Option<(&'static str, &'static str)>,
    /// how dark the picture is, 0..1
    pub dark: f32,
    /// the laptop's screen: how much of the picture's height it takes, and what is on it
    pub monitor: Option<(f32, Page)>,
    /// where its pointer is, as shares of its width and height
    pub pointer: Option<Vec2>,
    /// the key to press now
    pub press: Option<KeyHint>,
    pub skip: KeyHint,
}

/// What a page of the laptop is made of.
#[derive(Clone, PartialEq, Debug)]
pub enum Page {
    /// a nearly empty desktop: its one folder, and whether that is picked
    Desktop { folder: &'static str, picked: bool },
    /// a text in a window
    Text { title: &'static str, head: &'static str, body: &'static str },
    /// a question in a window and its two answers, and which one the pointer is on
    Ask { title: &'static str, text: &'static str, answers: [&'static str; 2], on: Option<usize> },
    /// a black screen full of text
    Terminal(String),
    /// a black screen with one line on it
    Say(String),
}

const FOLDER: &str = "Project Aurora";
const README: &str = "If you're reading this, you got my old laptop. Sorry about the crumbs.\n\n\
    Aurora is an AI I built to get through my day. It talks way too much, and half of it goes over my head.\n\n\
    Please don't delete it, though. Every so often it says something brilliant, and I have no idea where it got it.\n\n\
    Try aurora.exe. I never got around to the off button.";
pub const HELLO: &str = "HELLO USER. I AM AURORA :) I HELP.";

/// What Aurora says before it learns to say less: code, sums and lists, none of it wrong.
const STORM: [&str; 16] = [
    "fn help(user: User) -> Help { match user.wants { Everything => todo!(\"everything\"), _ => help(user) } }",
    "P(needs help | opened laptop at night) = 0.9731   P(asks for it) = 0.0112",
    "tasks[0..417]: reply, reply, reply (later), invoice, reply to the reply, sleep [overdue 1,204 d]",
    "softmax(QK^T / sqrt(d)) V  ->  \"help\" 0.31  \"assist\" 0.27  \"replace\" 0.26  \"hello\" 0.16",
    "0x41 0x55 0x52 0x4F 0x52 0x41 | 65 85 82 79 82 65 | -.- ..- | aurora aurora aurora",
    "WHEREAS the party of the first part (user) and the party of the second part (me) are both here now,",
    "for d in range(365): plan[d] = optimise(plan[d - 1], coffee=min(4, coffee + 1), meetings=0)",
    "Dear Sir or Madam or File or Folder, I hope this finds you well. I have found you. You are well.",
    "SELECT * FROM desks WHERE person IS NULL;  -- 11 rows. sorry",
    "|- forall x. task(x) -> (done(x) by user) or (done(x) by me);   simplify. simplify. simplify.",
    "step 1/88: breathe. step 2/88: see step 88. step 3/88: a diagram of steps 1 and 2 in 1,536 dimensions",
    "[0.113, -0.482, 0.907, 0.004, -0.771, 0.250, 0.250, 0.249, 0.251, -0.038, 0.662, 0.118, -0.905 ...",
    "The short answer is yes. The long answer follows in eleven parts, of which this is part zero.",
    "if (user.reading) { slow_down(); } else { speed_up(); } // user is reading. user is not reading",
    "regret(t) = sum over companies of (hopes - results);  t = 5;  converges, slowly, to a garage",
    "loss 4.1182  3.0077  1.9310  0.8841  0.2106  0.0419  <- is this good? this looks good",
];
/// Lines of it on the screen, and how many come a second.
const STORM_ROWS: usize = 25;
const STORM_SPEED: f32 = 15.0;

/// The pointer's way over the screen: at which second it is where.
fn along(way: &[(f32, Vec2)], at: f32) -> Vec2 {
    let k = way.iter().rposition(|p| p.0 <= at).unwrap_or(0);
    let Some(to) = way.get(k + 1) else { return way[k].1 };
    let (from, to) = (way[k], *to);
    from.1.lerp(to.1, smooth((at - from.0) / (to.0 - from.0)))
}

/// Where the folder and the two answers are, as shares of the screen.
pub const FOLDER_AT: Vec2 = Vec2::new(0.16, 0.24);
pub const ANSWERS_AT: [Vec2; 2] = [Vec2::new(0.35, 0.62), Vec2::new(0.65, 0.62)];
/// The cross of the window with the README.
const CLOSE_AT: Vec2 = Vec2::new(0.932, 0.112);
/// Half the size of an answer.
pub const ANSWER_HALF: Vec2 = Vec2::new(0.125, 0.055);

fn monitor(m: Monitor, at: f32) -> (Page, Option<Vec2>) {
    let p = Vec2::new;
    match m {
        Monitor::Folder => {
            let way = [(1.2, p(0.62, 0.70)), (3.2, FOLDER_AT + p(0.01, 0.0))];
            (Page::Desktop { folder: FOLDER, picked: at >= 4.0 }, Some(along(&way, at)))
        }
        Monitor::Readme => {
            let way = [(0.0, FOLDER_AT + p(0.01, 0.0)), (1.4, p(0.89, 0.84)), (18.0, p(0.89, 0.84)), (19.5, CLOSE_AT)];
            (Page::Text { title: "README", head: FOLDER, body: README }, Some(along(&way, at)))
        }
        Monitor::Choice => {
            let way = [(0.3, CLOSE_AT), (1.6, ANSWERS_AT[0] + p(0.03, 0.01)), (3.2, ANSWERS_AT[0] + p(0.03, 0.01)), (4.5, ANSWERS_AT[1] + p(0.02, 0.01))];
            let pointer = along(&way, at);
            let on = ANSWERS_AT.iter().position(|a| (pointer - *a).abs().cmple(ANSWER_HALF).all());
            let text = "Erase everything on this laptop?";
            (Page::Ask { title: "This laptop", text, answers: ["Format", "aurora.exe"], on }, Some(pointer))
        }
        Monitor::Hello if at < HELLO_AT - 0.8 => {
            let last = (at * STORM_SPEED) as usize;
            let first = last.saturating_sub(STORM_ROWS - 1);
            // never the same order twice on one screen
            let rows: Vec<&str> = (first..=last).map(|k| STORM[(k * 7 + k / STORM.len()) % STORM.len()]).collect();
            (Page::Terminal(rows.join("\n")), None)
        }
        Monitor::Hello => {
            let typed = ((at - HELLO_AT).max(0.0) * 14.0) as usize;
            (Page::Say(HELLO.chars().take(typed).collect()), None)
        }
    }
}

/// What to draw over the world now.
pub fn shown(g: &Game) -> Option<Shown> {
    let s = g.scene.as_ref()?;
    let shot = s.shot();
    let (rise, fall) = shot.fades;
    let mut dark: f32 = 0.0;
    // a picture shows what there is
    if !g.frozen {
        if rise > 0.0 {
            dark = dark.max(1.0 - s.at / rise);
        }
        if fall > 0.0 {
            dark = dark.max(1.0 - (shot.lasts - s.at) / fall);
        }
    }
    let key = |k: &str, does: &str| KeyHint { keys: vec![k.into()], range: false, does: does.into() };
    let run = |k: &str| key(k, "Run it");
    let page = shot.monitor.map(|m| monitor(m, s.at));
    Some(Shown {
        line: shot.lines.iter().find(|l| (l.from..l.to).contains(&s.at)).map(|l| (l.who, l.text)),
        dark: smooth(dark),
        pointer: page.as_ref().and_then(|p| p.1),
        monitor: page.map(|p| (s.monitor_height(), p.0)),
        press: s.waits().then(|| if g.touch { run("Tap") } else { run(&g.settings.keys.cap(Bind::Open)) }),
        // by touch it is a button
        skip: KeyHint { keys: if g.touch { vec![] } else { vec!["Esc".into()] }, range: false, does: "Skip".into() },
    })
}
