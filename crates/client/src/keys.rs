//! Which key does what: every action a key can ask for, the key it has unless the player changes it, and
//! what the keys held this frame mean. The adapter only reports keys by their code; the hints on screen take
//! their key from here, so they follow every change.
//!
//! Esc is not on the list: it always closes, goes back or pauses, so that nobody can lock themselves out.
//! The mouse buttons and the wheel are fixed too. The arrows and the right Shift do what W, A, S, D and the
//! left one do, unless they are given another job.

use std::collections::BTreeMap;

use glam::Vec2;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::game::{Command, View};
use crate::gear::Gear;

/// A key by its place on the keyboard: its code (as browsers and Bevy call it) and what its cap says.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Key(pub &'static str);

/// Every key that can be given a job: (code, cap).
const CAPS: [(&str, &str); 94] = [
    ("KeyA", "A"), ("KeyB", "B"), ("KeyC", "C"), ("KeyD", "D"), ("KeyE", "E"), ("KeyF", "F"), ("KeyG", "G"),
    ("KeyH", "H"), ("KeyI", "I"), ("KeyJ", "J"), ("KeyK", "K"), ("KeyL", "L"), ("KeyM", "M"), ("KeyN", "N"),
    ("KeyO", "O"), ("KeyP", "P"), ("KeyQ", "Q"), ("KeyR", "R"), ("KeyS", "S"), ("KeyT", "T"), ("KeyU", "U"),
    ("KeyV", "V"), ("KeyW", "W"), ("KeyX", "X"), ("KeyY", "Y"), ("KeyZ", "Z"),
    ("Digit1", "1"), ("Digit2", "2"), ("Digit3", "3"), ("Digit4", "4"), ("Digit5", "5"),
    ("Digit6", "6"), ("Digit7", "7"), ("Digit8", "8"), ("Digit9", "9"), ("Digit0", "0"),
    ("F1", "F1"), ("F2", "F2"), ("F3", "F3"), ("F4", "F4"), ("F5", "F5"), ("F6", "F6"),
    ("F7", "F7"), ("F8", "F8"), ("F9", "F9"), ("F10", "F10"), ("F11", "F11"), ("F12", "F12"),
    ("Minus", "-"), ("Equal", "+"), ("BracketLeft", "["), ("BracketRight", "]"), ("Backslash", "\\"),
    ("Semicolon", ";"), ("Quote", "'"), ("Backquote", "`"), ("Comma", ","), ("Period", "."), ("Slash", "/"),
    ("IntlBackslash", "<"),
    ("Space", "Space"), ("Tab", "Tab"), ("Enter", "Enter"), ("CapsLock", "Caps"),
    ("ShiftLeft", "Shift"), ("ShiftRight", "Right Shift"), ("ControlLeft", "Ctrl"), ("ControlRight", "Right Ctrl"),
    ("AltLeft", "Alt"), ("AltRight", "Right Alt"),
    ("ArrowUp", "Up"), ("ArrowDown", "Down"), ("ArrowLeft", "Left"), ("ArrowRight", "Right"),
    ("Insert", "Ins"), ("Home", "Home"), ("End", "End"), ("PageUp", "PgUp"), ("PageDown", "PgDn"),
    ("Numpad0", "Num 0"), ("Numpad1", "Num 1"), ("Numpad2", "Num 2"), ("Numpad3", "Num 3"), ("Numpad4", "Num 4"),
    ("Numpad5", "Num 5"), ("Numpad6", "Num 6"), ("Numpad7", "Num 7"), ("Numpad8", "Num 8"), ("Numpad9", "Num 9"),
    ("NumpadAdd", "Num +"), ("NumpadSubtract", "Num -"), ("NumpadMultiply", "Num *"), ("NumpadDivide", "Num /"),
    ("NumpadEnter", "Num Enter"),
];

pub const ESCAPE: &str = "Escape";
/// While a key is being chosen: leave the action without one.
pub const CLEAR: &str = "Delete";

impl Key {
    /// A key by its code. None for one that can't be given a job.
    pub fn named(code: &str) -> Option<Key> {
        CAPS.iter().find(|(c, _)| *c == code).map(|(c, _)| Key(c))
    }

    pub fn cap(self) -> &'static str {
        CAPS.iter().find(|(c, _)| *c == self.0).map_or(self.0, |(_, cap)| cap)
    }
}

/// When an action listens: two actions share a key without a conflict only if they never listen at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    Always,
    OnFoot,
    OnMap,
}

macro_rules! binds {
    ($($group:literal: $($bind:ident $does:literal $key:literal $when:ident,)+)+) => {
        /// What a key can do.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum Bind { $($($bind,)+)+ }

        impl Bind {
            pub const ALL: &[Bind] = &[$($(Bind::$bind,)+)+];

            /// The name it is saved under, never shown.
            pub fn name(self) -> &'static str {
                match self { $($(Bind::$bind => stringify!($bind),)+)+ }
            }

            pub fn does(self) -> &'static str {
                match self { $($(Bind::$bind => $does,)+)+ }
            }

            pub fn usual(self) -> Key {
                Key(match self { $($(Bind::$bind => $key,)+)+ })
            }

            pub fn when(self) -> When {
                match self { $($(Bind::$bind => When::$when,)+)+ }
            }

            pub fn group(self) -> &'static str {
                match self { $($(Bind::$bind => $group,)+)+ }
            }
        }
    };
}

binds! {
    "Move":
        Forward "Walk forward" "KeyW" Always,
        Back "Walk back" "KeyS" Always,
        Left "Walk left" "KeyA" Always,
        Right "Walk right" "KeyD" Always,
        Run "Run" "ShiftLeft" OnFoot,
        Jump "Jump" "Space" OnFoot,
    "Build":
        BuildMenu "Build menu" "KeyQ" OnFoot,
        Rotate "Rotate" "KeyR" Always,
        Dismantle "Dismantle" "KeyF" Always,
        Undo "Undo" "KeyZ" Always,
    "Gear":
        Scooter "Scooter: on and off" "KeyV" OnFoot,
        Laptop "Laptop: any building" "KeyI" Always,
        CopyMachine "Copy a line" "KeyC" Always,
        CompanyCar "Company car" "KeyY" Always,
    "Machines":
        Open "Open a machine, or talk" "KeyE" OnFoot,
        Upgrade "Upgrade" "KeyU" Always,
        Automate "Automate" "KeyT" Always,
        ClearJam "Clear a jam" "KeyJ" Always,
    "Map":
        Map "Map, and back" "KeyM" Always,
        Storey "Other storey" "KeyX" OnMap,
        TurnLeft "Turn left" "KeyQ" OnMap,
        TurnRight "Turn right" "KeyE" OnMap,
        DroneMenu "Build menu, with the drone" "KeyB" OnMap,
    "Game":
        Research "Research" "Tab" Always,
        Clients "Clients and gear" "KeyO" Always,
        Glossary "Glossary: what things are for" "KeyB" OnFoot,
        GotIt "Got it: put a card away" "KeyG" Always,
        AskAurora "Ask Aurora what to do" "KeyX" OnFoot,
        Pause "Pause time" "KeyP" Always,
        Slower "Slower" "Minus" Always,
        Faster "Faster" "Equal" Always,
        Mute "Sound on or off" "KeyN" Always,
        Softer "Softer" "BracketLeft" Always,
        Louder "Louder" "BracketRight" Always,
        Save "Save" "KeyK" Always,
        Load "Load" "KeyL" Always,
        AllKeys "List of keys" "KeyH" Always,
        Frames "Frame rate" "F3" Always,
    "Hotbar":
        Slot1 "Slot 1" "Digit1" Always,
        Slot2 "Slot 2" "Digit2" Always,
        Slot3 "Slot 3" "Digit3" Always,
        Slot4 "Slot 4" "Digit4" Always,
        Slot5 "Slot 5" "Digit5" Always,
        Slot6 "Slot 6" "Digit6" Always,
        Slot7 "Slot 7" "Digit7" Always,
        Slot8 "Slot 8" "Digit8" Always,
        Slot9 "Slot 9" "Digit9" Always,
        Slot10 "Slot 10" "Digit0" Always,
}

/// Keys that do the same as another, as long as they have no job of their own.
const SECOND: [(Bind, &str); 5] =
    [(Bind::Forward, "ArrowUp"), (Bind::Back, "ArrowDown"), (Bind::Left, "ArrowLeft"), (Bind::Right, "ArrowRight"), (Bind::Run, "ShiftRight")];

impl Bind {
    fn named(name: &str) -> Option<Bind> {
        Bind::ALL.iter().copied().find(|b| b.name() == name)
    }

    /// The key of a hotbar slot, 1..=10.
    pub fn slot(n: usize) -> Option<Bind> {
        let first = Bind::ALL.iter().position(|b| *b == Bind::Slot1)?;
        Bind::ALL.get(first + n.checked_sub(1)?).copied()
    }

    /// What a press asks for; None for the ones that count while they are held.
    fn command(self) -> Option<Command> {
        Some(match self {
            Bind::Forward | Bind::Back | Bind::Left | Bind::Right | Bind::Run | Bind::Jump | Bind::TurnLeft | Bind::TurnRight => return None,
            Bind::BuildMenu | Bind::DroneMenu => Command::ToggleBuildMenu,
            Bind::Rotate => Command::Rotate,
            Bind::Dismantle => Command::ToggleDismantle,
            Bind::Undo => Command::Undo,
            Bind::Scooter => Command::Use(Gear::Scooter),
            Bind::Laptop => Command::Use(Gear::Laptop),
            Bind::CopyMachine => Command::Use(Gear::CopyMachine),
            Bind::CompanyCar => Command::Use(Gear::CompanyCar),
            Bind::Open => Command::Interact,
            Bind::Upgrade => Command::Upgrade,
            Bind::Automate => Command::Automate,
            Bind::ClearJam => Command::ClearJam,
            Bind::Map => Command::ToggleView,
            Bind::Storey => Command::OtherStorey,
            Bind::Research => Command::ToggleResearch,
            Bind::Clients => Command::ToggleClients,
            Bind::Glossary => Command::ToggleGlossary,
            Bind::GotIt => Command::GotIt,
            Bind::AskAurora => Command::AskAurora,
            Bind::Pause => Command::Pause,
            Bind::Slower => Command::Slower,
            Bind::Faster => Command::Faster,
            Bind::Mute => Command::ToggleMute,
            Bind::Softer => Command::Softer,
            Bind::Louder => Command::Louder,
            Bind::Save => Command::Save,
            Bind::Load => Command::Load,
            Bind::AllKeys => Command::ToggleKeys,
            Bind::Frames => Command::ToggleFrames,
            Bind::Slot1 => Command::Slot(1),
            Bind::Slot2 => Command::Slot(2),
            Bind::Slot3 => Command::Slot(3),
            Bind::Slot4 => Command::Slot(4),
            Bind::Slot5 => Command::Slot(5),
            Bind::Slot6 => Command::Slot(6),
            Bind::Slot7 => Command::Slot(7),
            Bind::Slot8 => Command::Slot(8),
            Bind::Slot9 => Command::Slot(9),
            Bind::Slot10 => Command::Slot(10),
        })
    }

    fn listens(self, view: View) -> bool {
        match self.when() {
            When::Always => true,
            When::OnFoot => view == View::Walk,
            When::OnMap => view == View::Overhead,
        }
    }
}

/// What the keys of one frame mean.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Meant {
    pub commands: Vec<Command>,
    /// (right, forward), -1..1
    pub wish: Vec2,
    pub sprint: bool,
    pub jump: bool,
    /// the map: left (+) or right (-)
    pub turn: f32,
}

/// The player's keys: only what differs from the usual ones is kept, so a new action gets its usual key.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Keys(BTreeMap<Bind, Option<Key>>);

impl Keys {
    /// The key of an action, if it has one.
    pub fn of(&self, b: Bind) -> Option<Key> {
        self.0.get(&b).copied().unwrap_or(Some(b.usual()))
    }

    /// What to print on its key cap; "?" when it has none.
    pub fn cap(&self, b: Bind) -> String {
        self.of(b).map_or("?", Key::cap).into()
    }

    pub fn set(&mut self, b: Bind, key: Option<Key>) {
        if key == Some(b.usual()) {
            self.0.remove(&b);
        } else {
            self.0.insert(b, key);
        }
    }

    pub fn changed(&self) -> bool {
        !self.0.is_empty()
    }

    /// The other actions the key of this one also does, at the same time.
    pub fn conflicts(&self, b: Bind) -> Vec<Bind> {
        let Some(key) = self.of(b) else { return Vec::new() };
        let together = |o: Bind| b.when() == When::Always || o.when() == When::Always || b.when() == o.when();
        Bind::ALL.iter().copied().filter(|&o| o != b && self.of(o) == Some(key) && together(o)).collect()
    }

    /// Read the keys held and the ones just pressed.
    pub fn read(&self, held: &[Key], pressed: &[Key], view: View) -> Meant {
        let taken = |code: &str| Bind::ALL.iter().any(|&o| o.listens(view) && self.of(o).is_some_and(|k| k.0 == code));
        let is = |b: Bind, down: &[Key]| {
            let second = SECOND.iter().find(|(s, code)| *s == b && !taken(code));
            b.listens(view) && down.iter().any(|k| self.of(b) == Some(*k) || second.is_some_and(|s| s.1 == k.0))
        };
        let axis = |plus: Bind, minus: Bind| is(plus, held) as i32 as f32 - is(minus, held) as i32 as f32;
        Meant {
            commands: Bind::ALL.iter().filter(|b| is(**b, pressed)).filter_map(|b| b.command()).collect(),
            wish: Vec2::new(axis(Bind::Right, Bind::Left), axis(Bind::Forward, Bind::Back)),
            sprint: is(Bind::Run, held),
            jump: is(Bind::Jump, pressed),
            turn: axis(Bind::TurnLeft, Bind::TurnRight),
        }
    }
}

impl Serialize for Keys {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_map(self.0.iter().map(|(b, k)| (b.name(), k.map(|k| k.0))))
    }
}

/// Actions and keys this version doesn't know are passed over.
impl<'de> Deserialize<'de> for Keys {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let saved = BTreeMap::<String, Option<String>>::deserialize(d)?;
        let known = saved.into_iter().filter_map(|(b, k)| {
            let key = match k {
                None => None,
                Some(code) => Some(Key::named(&code)?),
            };
            Some((Bind::named(&b)?, key))
        });
        Ok(Keys(known.collect()))
    }
}
