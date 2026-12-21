//! Touch controls for phones and tablets (Ivan, 2026-12-21, while he travels): a move stick on the
//! left, drag on the right to look, tap to use what the crosshair points at, and on-screen
//! buttons for the rest. Engine-free: the adapter hands in raw touches each frame and draws
//! `TouchPad::layout` and `TouchPad::stick`.

use std::collections::HashMap;

use glam::Vec2;

use crate::game::{Command, Input, View};

/// What a finger did this frame. Positions are in logical window pixels, y down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    Start,
    Move,
    End,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touch {
    pub id: u64,
    pub phase: Phase,
    pub pos: Vec2,
}

/// What an on-screen button does.
#[derive(Clone, Debug, PartialEq)]
pub enum Button {
    /// place (or paint, while held) what is in hand, at the crosshair
    Build,
    /// remove what the crosshair points at
    Remove,
    Jump,
    Command(Command),
}

#[derive(Clone, Debug, PartialEq)]
pub struct TouchButton {
    pub button: Button,
    pub label: &'static str,
    pub centre: Vec2,
    pub radius: f32,
}

impl TouchButton {
    fn hit(&self, p: Vec2) -> bool {
        p.distance(self.centre) <= self.radius * 1.1
    }
}

/// Room kept free at the bottom of the screen for the hotbar, in logical pixels.
pub const HOTBAR_ROOM: f32 = 70.0;
/// Room kept free at the top of the screen for the top bar, in logical pixels.
pub const TOP_ROOM: f32 = 70.0;
/// A tap is a touch shorter than this, in seconds or in frames (for slow phones)...
const TAP_SECONDS: f32 = 0.35;
const TAP_FRAMES: u32 = 4;
/// ...that moved less than this, in pixels.
const TAP_SLOP: f32 = 14.0;
/// Look speed of a drag, relative to the same distance of mouse movement.
const LOOK_GAIN: f32 = 1.6;
/// Map view: wheel steps per pixel dragged up.
const ZOOM_PER_PIXEL: f32 = 0.03;
/// The stick reaches full speed this many button sizes from where the finger landed...
const STICK_REACH: f32 = 1.2;
/// ...and sprints past this fraction beyond full speed.
const SPRINT_PAST: f32 = 1.5;

#[derive(Clone, Debug)]
enum Role {
    Stick { origin: Vec2, pos: Vec2 },
    Look { last: Vec2, moved: f32, since: f32, since_frame: u32 },
    Button(Button),
}

/// One frame of touch, in game terms.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TouchFrame {
    pub wish: Vec2,
    pub sprint: bool,
    /// drag on the look side, in pixels
    pub look: Vec2,
    /// a quick tap on the look side: use what the crosshair points at
    pub tap: bool,
    pub build_pressed: bool,
    pub build_held: bool,
    pub remove: bool,
    pub jump: bool,
    pub commands: Vec<Command>,
    /// with a window open: pixels to scroll it by (down positive)
    pub scroll: f32,
}

/// The fingers on the screen and what each one is doing.
#[derive(Clone, Debug, Default)]
pub struct TouchPad {
    fingers: HashMap<u64, Role>,
    clock: f32,
    frames: u32,
    /// a finger has touched the screen: this is a touch device
    pub active: bool,
}

/// Size of an on-screen button for this screen, in logical pixels.
pub fn button_size(screen: Vec2) -> f32 {
    (screen.min_element() * 0.13).clamp(44.0, 76.0)
}

impl TouchPad {
    /// The on-screen buttons for this screen, view and window: the ones a thumb uses all the time
    /// in a cluster at the bottom right, the rest in a row (or two) under the top bar.
    pub fn layout(screen: Vec2, view: View, window_open: bool) -> Vec<TouchButton> {
        let s = button_size(screen);
        let gap = s * 0.25;
        let r = s / 2.0;
        let m = 12.0;
        let col = |i: f32| screen.x - m - r - i * (s + gap);
        let row = |i: f32| screen.y - HOTBAR_ROOM - m - r - i * (s + gap);
        let at = |button: Button, label, c: f32, rw: f32| TouchButton { button, label, centre: Vec2::new(col(c), row(rw)), radius: r };
        let cmd = Button::Command;
        // the top row: smaller buttons, right-aligned, wrapping onto a second row on narrow screens
        let top = |items: Vec<(Button, &'static str)>| {
            let small = s * 0.8;
            let step = small + gap;
            let fits = (((screen.x * 0.6 - m) / step).floor() as usize).max(1);
            items
                .into_iter()
                .enumerate()
                .map(|(k, (button, label))| {
                    let (c, rw) = ((k % fits) as f32, (k / fits) as f32);
                    let centre = Vec2::new(screen.x - m - small / 2.0 - c * step, TOP_ROOM + small / 2.0 + rw * step);
                    TouchButton { button, label, centre, radius: small / 2.0 }
                })
                .collect::<Vec<_>>()
        };
        if window_open {
            return top(vec![(cmd(Command::ToggleResearch), "Close")]);
        }
        match view {
            View::Walk => {
                let mut build = at(Button::Build, "Build", 0.0, 0.0);
                build.radius = r * 1.2;
                let mut out = vec![
                    build,
                    at(Button::Remove, "Remove", 1.0, 0.0),
                    at(Button::Jump, "Jump", 0.0, 1.0),
                    at(cmd(Command::Rotate), "Rotate", 1.0, 1.0),
                    at(cmd(Command::NextSlot), "Next", 0.0, 2.0),
                    at(cmd(Command::PrevSlot), "Prev", 1.0, 2.0),
                ];
                out.extend(top(vec![
                    (cmd(Command::ToggleResearch), "Research"),
                    (cmd(Command::ToggleView), "Map"),
                    (cmd(Command::Slot(0)), "Hand"),
                    (cmd(Command::Undo), "Undo"),
                    (cmd(Command::Upgrade), "Upgrade"),
                    (cmd(Command::Automate), "Automate"),
                    (cmd(Command::Rehire), "Rehire"),
                    (cmd(Command::ClearJam), "Clear jam"),
                ]));
                out
            }
            View::Overhead => top(vec![(cmd(Command::ToggleResearch), "Research"), (cmd(Command::ToggleView), "Walk")]),
        }
    }

    /// Where the move stick is drawn: (where the finger landed, where it is now), if one is down.
    pub fn stick(&self) -> Option<(Vec2, Vec2)> {
        self.fingers.values().find_map(|r| match r {
            Role::Stick { origin, pos } => Some((*origin, *pos)),
            _ => None,
        })
    }

    /// Take this frame's touches.
    pub fn update(&mut self, dt: f32, touches: &[Touch], screen: Vec2, view: View, window_open: bool) -> TouchFrame {
        self.clock += dt;
        self.frames += 1;
        let mut f = TouchFrame::default();
        let buttons = Self::layout(screen, view, window_open);
        for t in touches {
            self.active = true;
            match t.phase {
                Phase::Start => {
                    let role = if let Some(b) = buttons.iter().find(|b| b.hit(t.pos)) {
                        match &b.button {
                            Button::Build => f.build_pressed = true,
                            Button::Remove => f.remove = true,
                            Button::Jump => f.jump = true,
                            Button::Command(c) => f.commands.push(c.clone()),
                        }
                        Role::Button(b.button.clone())
                    } else if !window_open && t.pos.x < screen.x * 0.4 && self.stick().is_none() {
                        Role::Stick { origin: t.pos, pos: t.pos }
                    } else {
                        Role::Look { last: t.pos, moved: 0.0, since: self.clock, since_frame: self.frames }
                    };
                    self.fingers.insert(t.id, role);
                }
                Phase::Move => match self.fingers.get_mut(&t.id) {
                    Some(Role::Stick { pos, .. }) => *pos = t.pos,
                    Some(Role::Look { last, moved, .. }) => {
                        let d = t.pos - *last;
                        f.look += d;
                        *moved += d.length();
                        *last = t.pos;
                    }
                    _ => {}
                },
                Phase::End => {
                    if let Some(Role::Look { moved, since, since_frame, .. }) = self.fingers.remove(&t.id)
                        && moved < TAP_SLOP
                        && (self.clock - since < TAP_SECONDS || self.frames - since_frame <= TAP_FRAMES)
                        && !window_open
                    {
                        f.tap = true;
                    }
                }
            }
        }
        if let Some((origin, pos)) = self.stick() {
            let reach = button_size(screen) * STICK_REACH;
            let v = (pos - origin) / reach;
            f.sprint = v.length() > SPRINT_PAST;
            let v = v.clamp_length_max(1.0);
            f.wish = Vec2::new(v.x, -v.y);
        }
        f.build_held = self.fingers.values().any(|r| matches!(r, Role::Button(Button::Build)));
        if window_open {
            f.scroll = -f.look.y;
            f.look = Vec2::ZERO;
        }
        f
    }

    /// Merge a touch frame into the frame's input. On a touch device the game always counts as
    /// captured (there is no pointer to lock), except while a window is open.
    pub fn apply(&self, f: &TouchFrame, view: View, window_open: bool, input: &mut Input) {
        if !self.active {
            return;
        }
        input.commands.extend(f.commands.iter().cloned());
        input.pointer_locked = !window_open;
        match view {
            View::Walk => {
                if f.wish != Vec2::ZERO {
                    input.wish = f.wish;
                    input.sprint |= f.sprint;
                }
                input.mouse += f.look * LOOK_GAIN;
                input.primary_pressed |= f.tap || f.build_pressed;
                input.primary_held |= f.tap || f.build_held;
                input.secondary_pressed |= f.remove;
                input.jump |= f.jump;
            }
            View::Overhead => {
                if f.wish != Vec2::ZERO {
                    input.wish = f.wish;
                }
                input.wheel += -f.look.y * ZOOM_PER_PIXEL;
            }
        }
    }
}
