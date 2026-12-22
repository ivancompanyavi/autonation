//! The player's preferences: how the game looks and sounds, the mouse and the keys. They have a file of
//! their own, apart from the saved games, and hold for all of them. Each is a `Dial` on the Settings pages:
//! what it is called, what it says now and what turning it does. The adapter applies `Settings` and `Look`.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::keys::Keys;
use crate::saves::Storage;
use crate::sound::{self, MAX_VOLUME};

/// The name of the file.
pub const FILE: &str = "autonation-3d-settings";
/// The window the game opens in unless told otherwise.
pub const WINDOW: [u32; 2] = [1280, 720];
/// Degrees from the bottom of the picture to the top.
const FOV: (u32, u32, u32) = (50, 100, 5);
/// Percent of the usual speed of the mouse.
const MOUSE: (u32, u32, u32) = (10, 300, 10);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Quality {
    Low,
    Medium,
    #[default]
    High,
}

/// What a quality preset asks of the native build. High is the look the game is made for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// pixels across each of the sun's shadow pictures, and how many of them
    pub sun_shadow: usize,
    pub sun_rings: usize,
    /// ceiling lamps that cast shadows at a time
    pub shadow_lamps: usize,
    /// shade in the corners: 0 none, 1 coarse, 2 fine
    pub corner_shade: u8,
    /// light that shows in the air
    pub light_shafts: bool,
    pub grass: bool,
}

impl Quality {
    const ALL: [Quality; 3] = [Quality::Low, Quality::Medium, Quality::High];

    pub fn look(self) -> Look {
        match self {
            Quality::Low => Look { sun_shadow: 2048, sun_rings: 2, shadow_lamps: 0, corner_shade: 0, light_shafts: false, grass: false },
            Quality::Medium => Look { sun_shadow: 2048, sun_rings: 3, shadow_lamps: 3, corner_shade: 1, light_shafts: true, grass: true },
            Quality::High => Look { sun_shadow: 4096, sun_rings: 3, shadow_lamps: 6, corner_shade: 2, light_shafts: true, grass: true },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// (its fields stand beside the others: the file of the first versions had nothing else)
    #[serde(flatten)]
    pub sound: sound::Settings,
    pub full_screen: bool,
    /// None: the screen's own when full screen, `WINDOW` in a window
    pub resolution: Option<[u32; 2]>,
    /// a frame waits for the screen, so the picture never tears
    pub vsync: bool,
    pub quality: Quality,
    pub fov: u32,
    pub mouse: u32,
    pub invert: bool,
    pub guidance: bool,
    pub keys: Keys,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            sound: sound::Settings::default(),
            full_screen: false,
            resolution: None,
            vsync: true,
            quality: Quality::High,
            fov: 70,
            mouse: 100,
            invert: false,
            guidance: true,
            keys: Keys::default(),
        }
    }
}

impl Settings {
    /// Read the file. What it doesn't have, or has wrong, is as usual; the rest still counts.
    pub fn read(storage: &dyn Storage) -> Settings {
        let saved = storage.read(FILE).and_then(|t| serde_json::from_str::<Value>(&t).ok());
        let mut all = serde_json::to_value(Settings::default()).expect("plain data");
        let mut good = Settings::default();
        for (name, value) in saved.as_ref().and_then(Value::as_object).into_iter().flatten() {
            let before = all[name].clone();
            all[name] = value.clone();
            match Settings::deserialize(&all) {
                Ok(s) => good = s,
                Err(_) => all[name] = before,
            }
        }
        good.within_limits()
    }

    pub fn write(&self, storage: &mut dyn Storage) {
        // a preference that can't be saved still holds until the game closes
        let _ = storage.write(FILE, &serde_json::to_string(self).expect("plain data"));
    }

    fn within_limits(mut self) -> Settings {
        self.fov = self.fov.clamp(FOV.0, FOV.1);
        self.mouse = self.mouse.clamp(MOUSE.0, MOUSE.1);
        let s = &mut self.sound;
        for v in [&mut s.volume, &mut s.effects, &mut s.machines, &mut s.ambience] {
            *v = (*v).min(MAX_VOLUME);
        }
        self
    }
}

/// One thing to set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dial {
    Guidance,
    FullScreen,
    Resolution,
    Vsync,
    Quality,
    Fov,
    Volume,
    Effects,
    Machines,
    Ambience,
    Muted,
    Mouse,
    Invert,
}

/// The pages of the settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Game,
    Display,
    Sound,
    Controls,
}

impl Tab {
    pub const ALL: [Tab; 4] = [Tab::Game, Tab::Display, Tab::Sound, Tab::Controls];

    pub fn title(self) -> &'static str {
        match self {
            Tab::Game => "Game",
            Tab::Display => "Display",
            Tab::Sound => "Sound",
            Tab::Controls => "Controls",
        }
    }

    /// The pages that have something on them.
    pub fn shown(desktop: bool) -> Vec<Tab> {
        Tab::ALL.into_iter().filter(|t| !t.dials(desktop).is_empty()).collect()
    }

    /// What is on it. A browser decides about the window itself, and draws its own plain version.
    pub fn dials(self, desktop: bool) -> Vec<Dial> {
        match self {
            // the guidance itself is not in the game yet: `Dial::Guidance` goes here with it
            Tab::Game => vec![],
            Tab::Display if desktop => vec![Dial::FullScreen, Dial::Resolution, Dial::Vsync, Dial::Quality, Dial::Fov],
            Tab::Display => vec![Dial::Fov],
            Tab::Sound => vec![Dial::Muted, Dial::Volume, Dial::Effects, Dial::Machines, Dial::Ambience],
            Tab::Controls => vec![Dial::Mouse, Dial::Invert],
        }
    }
}

/// How a dial reads now.
#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
    pub label: &'static str,
    pub detail: &'static str,
    pub value: String,
    /// where it stands between its ends, 0..1, for a bar; None for a choice
    pub share: Option<f32>,
    /// it can go down, and up
    pub ends: (bool, bool),
    /// it is either on or off
    pub switch: Option<bool>,
}

fn size(r: [u32; 2]) -> String {
    format!("{} x {}", r[0], r[1])
}

impl Dial {
    /// The resolutions to choose from. `screen` is what the player's screen can show.
    fn resolutions(s: &Settings, screen: &[[u32; 2]]) -> Vec<Option<[u32; 2]>> {
        let mut sizes: Vec<[u32; 2]> = screen.iter().copied().chain([WINDOW]).chain(s.resolution).filter(|r| r[0] >= WINDOW[0] && r[1] >= WINDOW[1]).collect();
        sizes.sort();
        sizes.dedup();
        let own = s.full_screen.then_some(None);
        own.into_iter().chain(sizes.into_iter().map(|r| if !s.full_screen && r == WINDOW { None } else { Some(r) })).collect()
    }

    fn number(self, s: &mut Settings) -> Option<(&mut u32, (u32, u32, u32))> {
        match self {
            Dial::Fov => Some((&mut s.fov, FOV)),
            Dial::Mouse => Some((&mut s.mouse, MOUSE)),
            _ => None,
        }
    }

    fn volume(self, s: &mut Settings) -> Option<&mut u8> {
        match self {
            Dial::Volume => Some(&mut s.sound.volume),
            Dial::Effects => Some(&mut s.sound.effects),
            Dial::Machines => Some(&mut s.sound.machines),
            Dial::Ambience => Some(&mut s.sound.ambience),
            _ => None,
        }
    }

    fn switch(self, s: &mut Settings) -> Option<&mut bool> {
        match self {
            Dial::Guidance => Some(&mut s.guidance),
            Dial::FullScreen => Some(&mut s.full_screen),
            Dial::Vsync => Some(&mut s.vsync),
            Dial::Muted => Some(&mut s.sound.muted),
            Dial::Invert => Some(&mut s.invert),
            _ => None,
        }
    }

    fn words(self) -> (&'static str, &'static str) {
        match self {
            Dial::Guidance => ("Guidance", "What to do next, and a word about what is new"),
            Dial::FullScreen => ("Full screen", ""),
            Dial::Resolution => ("Resolution", "Fewer pixels draw faster"),
            Dial::Vsync => ("Wait for the screen", "No torn picture, and no more frames than the screen can show"),
            Dial::Quality => ("Quality", "Shadows, shade in corners, light in the air, grass. The picture takes a moment to change"),
            Dial::Fov => ("Field of view", "Measured from top to bottom"),
            Dial::Volume => ("Everything", ""),
            Dial::Effects => ("Effects", "Building, footsteps, deliveries and alarms"),
            Dial::Machines => ("Machines", "And belts"),
            Dial::Ambience => ("Background", "The air of the rooms and the yard"),
            Dial::Muted => ("Sound", ""),
            Dial::Mouse => ("Mouse speed", ""),
            Dial::Invert => ("Look up by pulling back", "Turns the mouse upside down"),
        }
    }

    pub fn read(self, settings: &Settings, screen: &[[u32; 2]]) -> Reading {
        let s = &mut settings.clone();
        let (label, detail) = self.words();
        let base = Reading { label, detail, value: String::new(), share: None, ends: (true, true), switch: None };
        if let Some(on) = self.switch(s).map(|b| *b) {
            // the switch says what is on, not what is off
            let on = if self == Dial::Muted { !on } else { on };
            return Reading { value: if on { "On".into() } else { "Off".into() }, switch: Some(on), ..base };
        }
        if let Some(v) = self.volume(s).map(|v| *v) {
            return Reading {
                value: format!("{}%", v as u32 * 100 / MAX_VOLUME as u32),
                share: Some(v as f32 / MAX_VOLUME as f32),
                ends: (v > 0, v < MAX_VOLUME),
                ..base
            };
        }
        if let Some((n, (lo, hi, _))) = self.number(s).map(|(n, l)| (*n, l)) {
            let unit = if self == Dial::Fov { "°" } else { "%" };
            return Reading { value: format!("{n}{unit}"), share: Some((n - lo) as f32 / (hi - lo) as f32), ends: (n > lo, n < hi), ..base };
        }
        if self == Dial::Quality {
            return Reading { value: format!("{:?}", s.quality), ends: (s.quality != Quality::Low, s.quality != Quality::High), ..base };
        }
        let all = Dial::resolutions(s, screen);
        let at = all.iter().position(|r| *r == s.resolution).unwrap_or(0);
        let value = match (s.resolution, s.full_screen) {
            (Some(r), _) => size(r),
            (None, true) => "The screen's own".into(),
            (None, false) => size(WINDOW),
        };
        Reading { value, ends: (at > 0, at + 1 < all.len()), ..base }
    }

    /// One step up (+1) or down (-1); a switch flips either way.
    pub fn turn(self, s: &mut Settings, by: i8, screen: &[[u32; 2]]) {
        if let Some(on) = self.switch(s) {
            *on = !*on;
        } else if let Some(v) = self.volume(s) {
            *v = v.saturating_add_signed(by).min(MAX_VOLUME);
            if self == Dial::Volume {
                // turning it either way brings the sound back
                s.sound.muted = false;
            }
        } else if let Some((n, (lo, hi, step))) = self.number(s) {
            *n = n.saturating_add_signed(by as i32 * step as i32).clamp(lo, hi);
        } else if self == Dial::Quality {
            let at = Quality::ALL.iter().position(|q| *q == s.quality).unwrap_or(0);
            s.quality = Quality::ALL[at.saturating_add_signed(by as isize).min(Quality::ALL.len() - 1)];
        } else {
            let all = Dial::resolutions(s, screen);
            let at = all.iter().position(|r| *r == s.resolution).unwrap_or(0);
            s.resolution = all[at.saturating_add_signed(by as isize).min(all.len() - 1)];
        }
    }

    /// Back to how it comes.
    pub fn reset(self, s: &mut Settings) {
        let usual = &mut Settings::default();
        if let (Some(b), Some(u)) = (self.switch(s), self.switch(usual)) {
            *b = *u;
        } else if let (Some(b), Some(u)) = (self.volume(s), self.volume(usual)) {
            *b = *u;
        } else if let (Some((n, _)), Some((u, _))) = (self.number(s), self.number(usual)) {
            *n = *u;
        } else if self == Dial::Quality {
            s.quality = usual.quality;
        } else {
            s.resolution = usual.resolution;
        }
    }
}
