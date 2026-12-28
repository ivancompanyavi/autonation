//! What faces do: everybody blinks, and whoever talks moves their lips to the words on the screen. There are no
//! voices, so the mouth reads the text aloud: a shape for each letter, a rest at every comma and full stop, and
//! still again when all is said.
//!
//! A face is so much of each shape in `SHAPES`, which the models of photographed people have
//! (`crates/game3d/models/rocketbox.py`; a test compares the two lists). The web's people have none.

use crate::people::bump;

pub const SHAPES: [&str; 6] = ["blink", "open", "wide", "round", "shut", "brows"];
const BLINK: usize = 0;
const OPEN: usize = 1;
const WIDE: usize = 2;
const ROUND: usize = 3;
const SHUT: usize = 4;
const BROWS: usize = 5;

/// How much there is of each shape, from 0 to 1.
pub type Face = [f32; SHAPES.len()];

/// Everybody blinks once in so many seconds, at some moment of them, for so long.
const BLINK_EVERY: f32 = 3.6;
const BLINK_TIME: f32 = 0.24;

/// Seconds that a letter, a space, a comma and the end of a sentence take.
const LETTER: f32 = 0.062;
const SPACE: f32 = 0.03;
const COMMA: f32 = 0.22;
const STOP: f32 = 0.42;
/// A mouth is on its way from the last sound to the next: it takes in the letters this many seconds around it.
const SLUR: f32 = 0.085;

/// Somebody's face at `now`; `seed` keeps them from blinking together. `words`: what they are saying, and for how long
/// they have been.
pub fn face(now: f32, seed: f32, words: Option<(&str, f32)>) -> Face {
    let mut out = words.map_or(Face::default(), |(text, since)| speaking(text, since));
    out[BLINK] = blink(now + seed * 1.7);
    out
}

fn blink(t: f32) -> f32 {
    let round = (t / BLINK_EVERY).floor();
    // some moment, always the same one for the same round
    let when = (round * 12.9898 + 4.1).sin().abs() * 437.585 % 1.0 * (BLINK_EVERY - BLINK_TIME);
    bump(t - round * BLINK_EVERY, when, when + BLINK_TIME)
}

/// The mouth for a letter, and how long it takes.
fn sound(c: char) -> (Face, f32) {
    let mut f = Face::default();
    let time = match c.to_ascii_lowercase() {
        ' ' | '\'' | '-' => SPACE,
        ',' | ';' | ':' => COMMA,
        '.' | '!' | '?' => STOP,
        c => {
            match c {
                'a' => f[OPEN] = 0.68,
                'e' => (f[OPEN], f[WIDE]) = (0.26, 0.50),
                'i' | 'y' => (f[OPEN], f[WIDE]) = (0.12, 0.65),
                'o' => (f[OPEN], f[ROUND]) = (0.38, 0.60),
                'u' | 'w' | 'q' => f[ROUND] = 0.85,
                'm' | 'b' | 'p' => f[SHUT] = 0.80,
                'f' | 'v' => f[SHUT] = 0.35,
                _ => (f[OPEN], f[WIDE]) = (0.18, 0.18),
            }
            LETTER
        }
    };
    (f, time)
}

/// The mouth of somebody who began to say `text` so many seconds ago. Their brows go up a little as a sentence begins.
fn speaking(text: &str, since: f32) -> Face {
    let mut out = Face::default();
    let (mut from, mut begins) = (0.0, true);
    for c in text.chars() {
        let (shape, time) = sound(c);
        let to = from + time;
        // how much of this letter is within reach of now
        let share = ((to.min(since + SLUR) - from.max(since - SLUR)) / (2.0 * SLUR)).max(0.0);
        for (o, s) in out.iter_mut().zip(shape) {
            *o += s * share;
        }
        if begins && time == LETTER {
            out[BROWS] = out[BROWS].max(0.35 * bump(since, from, from + 0.9));
            begins = false;
        }
        begins |= time == STOP;
        if from > since + SLUR {
            break;
        }
        from = to;
    }
    out
}

/// Seconds it takes to say something.
pub fn takes(text: &str) -> f32 {
    text.chars().map(|c| sound(c).1).sum()
}
