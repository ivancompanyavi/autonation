//! People: how their bodies move. A `Figure` is one pose of the skeleton that every person's model has
//! (`crates/game3d/models/people.py`); the functions here make one from what somebody is doing: walking,
//! standing around, typing at a desk, writing on a board, carrying something. Nothing is recorded: a
//! pose says where the hips, hands and feet are, and the arms and legs bend to reach them.
//!
//! Metres, Y up. A person faces -Z, so their right is +X; the origin is on the floor between the feet.
//! No engine here: `motion` decides who does what, and the adapter turns the model's bones.

use std::collections::HashMap;
use std::f32::consts::{PI, TAU};
use std::sync::OnceLock;

use autonation_sim::MachineType;
use autonation_sim::config::{Level, building};
use autonation_sim::types::MachineEntity;
use glam::{Mat3, Quat, Vec2, Vec3};

use crate::workplaces;

/// A joint of the skeleton: its name (the model's node is `bone_<name>`), the joint it hangs from, and
/// where it is in the pose the models were made in: standing, arms halfway out. In that pose nothing
/// is turned. The same table is in `people.py`; a test checks the models against this one.
pub struct Bone {
    pub name: &'static str,
    pub parent: Option<usize>,
    pub at: Vec3,
}

pub const BONES: usize = 25;
const HIPS: usize = 0;
const SPINE: usize = 1;
const CHEST: usize = 2;
const NECK: usize = 3;
const HEAD: usize = 4;
/// The first joint of the left and of the right side; the offsets below count from there.
const SIDES: [usize; 2] = [5, 15];
const CLAVICLE: usize = 0;
const UPPER_ARM: usize = 1;
const FOREARM: usize = 2;
const HAND: usize = 3;
const FINGERS: usize = 4;
const TIPS: usize = 5;
const THIGH: usize = 7;
const SHIN: usize = 8;
const FOOT: usize = 9;

const fn bone(name: &'static str, parent: usize, x: f32, y: f32, z: f32) -> Bone {
    Bone { name, parent: Some(parent), at: Vec3::new(x, y, z) }
}

macro_rules! skeleton {
    ($(($side:literal, $s:expr, $n:expr)),*) => {
        [
            Bone { name: "hips", parent: None, at: Vec3::new(0.0, 0.97, 0.0) },
            bone("spine", HIPS, 0.0, 1.07, 0.0),
            bone("chest", SPINE, 0.0, 1.23, 0.01),
            bone("neck", CHEST, 0.0, 1.49, 0.02),
            bone("head", NECK, 0.0, 1.59, 0.0),
            $(
                bone(concat!("clavicle_", $side), CHEST, $s * 0.03, 1.435, -0.015),
                bone(concat!("upperarm_", $side), $n + CLAVICLE, $s * 0.165, 1.425, 0.012),
                bone(concat!("forearm_", $side), $n + UPPER_ARM, $s * 0.327, 1.209, 0.012),
                bone(concat!("hand_", $side), $n + FOREARM, $s * 0.474, 1.013, 0.012),
                bone(concat!("fingers_", $side), $n + HAND, $s * 0.528, 0.941, 0.012),
                bone(concat!("tips_", $side), $n + FINGERS, $s * 0.552, 0.909, 0.012),
                bone(concat!("thumb_", $side), $n + HAND, $s * 0.483, 0.993, -0.018),
                bone(concat!("thigh_", $side), HIPS, $s * 0.09, 0.93, 0.0),
                bone(concat!("shin_", $side), $n + THIGH, $s * 0.095, 0.50, 0.0),
                bone(concat!("foot_", $side), $n + SHIN, $s * 0.10, 0.085, 0.02),
            )*
        ]
    };
}

pub const SKELETON: [Bone; BONES] = skeleton!(("l", -1.0, 5), ("r", 1.0, 15));

/// Where somebody's joints are in the pose of `SKELETON`.
pub type Body = [Vec3; BONES];

/// The bodies that are not like `SKELETON`, by model file (`rocketbox.py` writes them).
pub fn bodies() -> &'static HashMap<String, Body> {
    static BODIES: OnceLock<HashMap<String, Body>> = OnceLock::new();
    BODIES.get_or_init(|| {
        let all: HashMap<String, HashMap<String, [f32; 3]>> = serde_json::from_str(include_str!("bodies.json")).expect("bodies.json is what rocketbox.py wrote");
        all.into_iter().map(|(file, at)| (file, std::array::from_fn(|i| Vec3::from_array(at[SKELETON[i].name])))).collect()
    })
}

/// One pose: where the hips are and how far each joint is turned, in the frame of the joint it hangs from.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Figure {
    pub hips: Vec3,
    pub turns: [Quat; BONES],
    /// what is in their hands: of the things in their model, only this one shows
    pub carrying: Carry,
}

impl Figure {
    /// Part of the way from one pose to another.
    pub fn blend(&self, to: &Figure, share: f32) -> Figure {
        let share = share.clamp(0.0, 1.0);
        Figure {
            hips: self.hips.lerp(to.hips, share),
            turns: std::array::from_fn(|i| self.turns[i].slerp(to.turns[i], share)),
            carrying: if share < 0.5 { self.carrying } else { to.carrying },
        }
    }

    /// Eyes on somebody straight in front: the head stops wandering, all but a little.
    pub fn attentive(mut self, share: f32) -> Figure {
        for joint in [NECK, HEAD] {
            self.turns[joint] = self.turns[joint].slerp(Quat::IDENTITY, 0.85 * share);
        }
        self
    }

    /// Where every joint is, and how it is turned.
    pub fn joints(&self) -> [(Vec3, Quat); BONES] {
        self.joints_of(&std::array::from_fn(|i| SKELETON[i].at))
    }

    /// The same for a body whose joints are at `rest` in the pose the models were made in.
    pub fn joints_of(&self, rest: &Body) -> [(Vec3, Quat); BONES] {
        let mut out = [(self.hips, self.turns[HIPS]); BONES];
        for (i, b) in SKELETON.iter().enumerate().skip(1) {
            let p = b.parent.expect("only the hips hang from nothing");
            let (at, turn) = out[p];
            out[i] = (at + turn * (rest[i] - rest[p]), turn * self.turns[i]);
        }
        out
    }

    /// This pose for the person of this model. Photographed people have shoulders and arms of their own: hands that
    /// do something (type, write, hold a box) must be where the pose has them, so their arms bend to get there. Arms
    /// that hang just hang.
    pub fn on(mut self, file: &str) -> Figure {
        let Some(body) = bodies().get(file) else { return self };
        let (usual, own) = (self.joints(), self.joints_of(body));
        for first in SIDES {
            let [clavicle, upper, fore, hand] = [CLAVICLE, UPPER_ARM, FOREARM, HAND].map(|k| first + k);
            let raised = smooth(((usual[hand].0 - usual[upper].0).normalize_or(Vec3::NEG_Y).y + 0.93) / 0.09);
            if raised == 0.0 {
                continue;
            }
            let (shoulder, wrist) = (own[upper].0, own[hand].0.lerp(usual[hand].0, raised));
            let elbow = own[fore].0 - shoulder.lerp(own[hand].0, 0.5);
            let [a, b] = reach(shoulder, wrist, elbow, [body[upper], body[fore], body[hand]], Vec3::Z);
            let turn = usual[hand].1;
            let b = half_twisted(b, turn, (body[hand] - body[fore]).normalize());
            self.turns[upper] = (own[clavicle].1.inverse() * a).normalize();
            self.turns[fore] = (a.inverse() * b).normalize();
            self.turns[hand] = (b.inverse() * turn).normalize();
        }
        self
    }
}

/// Where a hand is wanted: the wrist, which way the elbow points, the fingers and the palm.
#[derive(Clone, Copy)]
struct Reach {
    wrist: Vec3,
    elbow: Vec3,
    fingers: Vec3,
    palm: Vec3,
    /// how far the fingers are closed: 0 straight, 1 a fist
    grip: f32,
}

/// Where a foot is wanted: the ankle, and how the foot is turned.
#[derive(Clone, Copy)]
struct Step {
    ankle: Vec3,
    turn: Quat,
}

/// A pose, by what is easy to say about it. The left side comes first.
#[derive(Clone, Copy)]
struct Stance {
    hips: Vec3,
    pelvis: Quat,
    /// bent over the spine and the chest
    back: Quat,
    /// turned over the neck and the head
    look: Quat,
    arms: [Reach; 2],
    feet: [Step; 2],
    carrying: Carry,
}

/// -1 for the left, 1 for the right.
fn sign(side: usize) -> f32 {
    side as f32 * 2.0 - 1.0
}

/// The turn that takes one pair of directions to another (only the part of `b` square to `a` counts).
fn turn_between(a: Vec3, b: Vec3, to_a: Vec3, to_b: Vec3) -> Quat {
    let frame = |a: Vec3, b: Vec3| {
        let a = a.normalize();
        let b = (b - a * a.dot(b)).normalize();
        Mat3::from_cols(a, b, a.cross(b))
    };
    Quat::from_mat3(&(frame(to_a, to_b) * frame(a, b).transpose())).normalize()
}

/// Bend a limb of two bones from `root` to reach `target`, its middle joint towards `pole`: the turns of
/// both bones. `rest` is where its three joints are at rest, and `bends` where its middle points then.
fn reach(root: Vec3, target: Vec3, pole: Vec3, rest: [Vec3; 3], bends: Vec3) -> [Quat; 2] {
    let (a, b) = (rest[0].distance(rest[1]), rest[1].distance(rest[2]));
    let to = target - root;
    // never quite straight, so the joint knows which way to bend
    let far = to.length().clamp((a - b).abs() + 0.02, (a + b) * 0.998);
    let along = to.normalize_or(Vec3::NEG_Y);
    let out = (pole - along * along.dot(pole)).normalize_or(bends);
    let cos = ((a * a + far * far - b * b) / (2.0 * a * far)).clamp(-1.0, 1.0);
    let mid = along * (a * cos) + out * (a * (1.0 - cos * cos).sqrt());
    let hinge = out.cross(along);
    let made = |from: Vec3, to: Vec3, now: Vec3| turn_between(to - from, bends.cross(to - from), now, hinge);
    [made(rest[0], rest[1], mid), made(rest[1], rest[2], along * far - mid)]
}

/// How far `q` turns around `axis`, in radians.
fn twist(q: Quat, axis: Vec3) -> f32 {
    let a = 2.0 * Vec3::new(q.x, q.y, q.z).dot(axis).atan2(q.w);
    (a + PI).rem_euclid(TAU) - PI
}

/// A forearm that takes half of the wrist's twist, as the two bones in it do. `axis` is where it points at rest.
fn half_twisted(fore: Quat, hand: Quat, axis: Vec3) -> Quat {
    fore * Quat::from_axis_angle(axis, twist(fore.inverse() * hand, axis) * 0.5)
}

/// Which way a hand's fingers and palm point at rest.
fn hand_at_rest(side: usize) -> (Vec3, Vec3) {
    let s = sign(side);
    (Vec3::new(0.6 * s, -0.8, 0.0), Vec3::new(-0.8 * s, -0.6, 0.0))
}

impl Stance {
    fn figure(&self) -> Figure {
        let half = |q: Quat| Quat::IDENTITY.slerp(q, 0.5);
        // turns against the room first; `Figure` wants them against the joint they hang from
        let mut whole = [Quat::IDENTITY; BONES];
        whole[HIPS] = self.pelvis;
        whole[SPINE] = self.pelvis * half(self.back);
        whole[CHEST] = whole[SPINE] * half(self.back);
        whole[NECK] = whole[CHEST] * half(self.look);
        whole[HEAD] = whole[NECK] * half(self.look);
        let at = |i: usize| SKELETON[i].at;
        let chest = self.hips + whole[HIPS] * (at(SPINE) - at(HIPS)) + whole[SPINE] * (at(CHEST) - at(SPINE));
        for (side, first) in SIDES.into_iter().enumerate() {
            let s = sign(side);
            let arm = &self.arms[side];
            let j = |k: usize| first + k;
            // the shoulder comes up with a raised arm
            let neck = chest + whole[CHEST] * (at(j(CLAVICLE)) - at(CHEST));
            let raise = ((arm.wrist.y - neck.y + 0.1) * 0.9).clamp(0.0, 0.4);
            whole[j(CLAVICLE)] = whole[CHEST] * Quat::from_rotation_z(raise * s);
            let shoulder = neck + whole[j(CLAVICLE)] * (at(j(UPPER_ARM)) - at(j(CLAVICLE)));
            let [upper, fore] = reach(shoulder, arm.wrist, arm.elbow, [at(j(UPPER_ARM)), at(j(FOREARM)), at(j(HAND))], Vec3::Z);
            let (fingers, palm) = hand_at_rest(side);
            let hand = turn_between(fingers, palm, arm.fingers, arm.palm);
            let fore = half_twisted(fore, hand, (at(j(HAND)) - at(j(FOREARM))).normalize());
            let curl = Quat::from_rotation_z(-s * arm.grip * 1.3);
            whole[j(UPPER_ARM)] = upper;
            whole[j(FOREARM)] = fore;
            whole[j(HAND)] = hand;
            whole[j(FINGERS)] = hand * curl;
            whole[j(TIPS)] = hand * curl * curl;
            whole[j(TIPS) + 1] = hand;

            let foot = &self.feet[side];
            let hip = self.hips + self.pelvis * (at(j(THIGH)) - at(HIPS));
            // knees point where the toes do
            let knee = foot.turn * Vec3::NEG_Z + Vec3::NEG_Z + Vec3::Y * 0.2;
            let [thigh, shin] = reach(hip, foot.ankle, knee, [at(j(THIGH)), at(j(SHIN)), at(j(FOOT))], Vec3::NEG_Z);
            whole[j(THIGH)] = thigh;
            whole[j(SHIN)] = shin;
            whole[j(FOOT)] = foot.turn;
        }
        let turns = std::array::from_fn(|i| SKELETON[i].parent.map_or(whole[i], |p| (whole[p].inverse() * whole[i]).normalize()));
        Figure { hips: self.hips, turns, carrying: self.carrying }
    }
}

/// Height of an ankle over the floor when the foot is flat.
const ANKLE: f32 = 0.085;

/// What people have with them when they are on their feet.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Carry {
    Nothing,
    /// everything they own, held in front with both hands
    Box,
    /// closed, under the right hand at the hip
    Laptop,
    /// of coffee, in the right hand; a sip now and then
    Mug,
    /// in the right hand, whether it writes or not
    Pen,
}

impl Carry {
    /// Its node in the models of people. Not everybody has every one.
    pub fn node(self) -> Option<&'static str> {
        match self {
            Carry::Nothing => None,
            Carry::Box => Some("carry_box"),
            Carry::Laptop => Some("carry_laptop"),
            Carry::Mug => Some("carry_mug"),
            Carry::Pen => Some("carry_pen"),
        }
    }
}

pub(crate) fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// 0 at both ends of `from..to`, 1 in the middle, smooth.
pub(crate) fn bump(x: f32, from: f32, to: f32) -> f32 {
    let x = ((x - from) / (to - from)).clamp(0.0, 1.0);
    smooth(x * 2.0) * smooth((1.0 - x) * 2.0)
}

/// Eyes that wander: slow, with stops, left and right and a little up.
pub(crate) fn look_around(t: f32) -> Quat {
    let yaw = 0.55 * smooth((t * 0.55).sin() * 0.9 + 0.5) * 2.0 - 0.55;
    let pitch = 0.08 + 0.07 * (t * 0.37).sin();
    Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch)
}

/// An arm that hangs, its wrist `forward` metres in front of the shoulder.
fn hanging(side: usize, hips: Vec3, forward: f32) -> Reach {
    let s = sign(side);
    let lift = 0.04 + 0.35 * forward.max(0.0).powi(2) + 0.04 * forward.max(0.0);
    Reach {
        wrist: Vec3::new(s * 0.24 + hips.x, hips.y - 0.045 + lift, hips.z - 0.03 - forward),
        elbow: Vec3::new(s * 0.35, 0.0, 1.0),
        fingers: Vec3::new(-s * 0.05, -1.0, -0.25 - forward),
        palm: Vec3::new(-s, 0.0, 0.25),
        grip: 0.35,
    }
}

/// Put what somebody carries in their hands. `t` is their own clock.
fn hold(p: &mut Stance, carry: Carry, t: f32) {
    let h = p.hips - SKELETON[HIPS].at;
    p.carrying = carry;
    match carry {
        Carry::Nothing | Carry::Pen => {}
        Carry::Box => {
            for side in 0..2 {
                let s = sign(side);
                p.arms[side] = Reach {
                    wrist: h + Vec3::new(s * 0.215, 1.03, -0.26),
                    elbow: Vec3::new(s * 0.5, -0.6, 0.8),
                    fingers: Vec3::new(-s * 0.1, -0.15, -1.0),
                    palm: Vec3::new(-s, 0.35, 0.0),
                    grip: 0.12,
                };
            }
        }
        Carry::Laptop => {
            p.arms[1] = Reach {
                wrist: h + Vec3::new(0.27, 1.02, -0.02),
                elbow: Vec3::new(0.35, 0.0, 1.0),
                fingers: Vec3::new(-0.05, -1.0, -0.2),
                palm: Vec3::new(-1.0, 0.0, 0.1),
                grip: 0.2,
            }
        }
        Carry::Mug => {
            // a sip every so often: up to the lips, tipped, and down again
            let sip = bump(t.rem_euclid(9.0), 0.0, 3.2);
            let low = h + Vec3::new(0.17, 1.10, -0.28);
            let lips = h + Vec3::new(0.115, 1.47, -0.225);
            let thumb = Vec3::Y.lerp(Vec3::new(0.0, 0.8, 0.65), smooth(sip * 1.6 - 0.6));
            let fingers = Vec3::new(-0.75, 0.1, -0.65).lerp(Vec3::new(-0.95, 0.2, -0.1), sip);
            p.arms[1] = Reach {
                wrist: low.lerp(lips, sip),
                elbow: Vec3::new(0.6, -0.8, 0.5),
                fingers,
                // the thumb points up: the palm is square to it and to the fingers
                palm: thumb.cross(fingers),
                grip: 0.55,
            };
        }
    }
}

/// Standing around: weight from one leg to the other, breathing, looking about.
pub fn standing(t: f32, carry: Carry) -> Figure {
    let sway = smooth(((t * 0.45).sin() * 1.6 + 1.0) / 2.0) * 2.0 - 1.0;
    let breath = (t * 1.7).sin();
    let hips = Vec3::new(0.03 * sway, 0.952 + 0.002 * breath, 0.0);
    let mut p = Stance {
        hips,
        pelvis: Quat::from_rotation_z(-0.035 * sway),
        back: Quat::from_rotation_z(0.05 * sway) * Quat::from_rotation_x(0.012 * breath) * Quat::from_rotation_y(0.05 * (t * 0.31).sin()),
        look: look_around(t),
        arms: [0, 1].map(|side| {
            let mut a = hanging(side, hips, 0.02 + 0.012 * (t * 0.8 + side as f32).sin());
            a.wrist.y += 0.004 * breath;
            a
        }),
        feet: [0, 1].map(|side| Step { ankle: Vec3::new(sign(side) * 0.125, ANKLE, 0.02), turn: Quat::from_rotation_y(-sign(side) * 0.22) }),
        carrying: Carry::Nothing,
    };
    hold(&mut p, carry, t);
    p.figure()
}

/// Metres a person covers in one cycle of walking: a step with each leg.
pub const STRIDE: f32 = 1.2;
/// Metres a second at an unhurried walk.
pub const STROLL: f32 = 1.25;
/// Share of the cycle that a foot is on the ground.
const GROUNDED: f32 = 0.62;
/// How far in front of the hips the heel lands.
const LANDS: f32 = 0.33;

/// A foot during a walk, `u` (0..1) of the way through its cycle: down in front, carried back with the
/// ground, off the ball of the foot, and swung forward again.
fn walking_foot(side: usize, u: f32) -> Step {
    let x = sign(side) * 0.085;
    let ball = 0.13;
    // on the ground: `flat` is where the ankle would be with the whole foot down
    let grounded = |u: f32| {
        let flat = -LANDS + STRIDE * u;
        let heel_up = 0.75 * smooth((u - 0.36) / (GROUNDED - 0.36) * 0.75) / smooth(0.75);
        let (sin, cos) = heel_up.sin_cos();
        let lift = Vec3::new(x, ANKLE * cos + ball * sin, flat - ball + ball * cos - ANKLE * sin);
        let toes_up = 0.28 * (1.0 - smooth(u / 0.1));
        (lift + Vec3::Y * 0.05 * toes_up.sin(), toes_up - heel_up)
    };
    let (ankle, pitch) = if u < GROUNDED {
        grounded(u)
    } else {
        let w = (u - GROUNDED) / (1.0 - GROUNDED);
        let ((from, a), (to, b)) = (grounded(GROUNDED), grounded(0.0));
        let e = w * w * (3.0 - 2.0 * w);
        // the foot swings a little inwards past the other, and high enough to clear the floor
        (from.lerp(to, e) + Vec3::Y * 0.035 * (w * PI).sin(), a + (b - a) * smooth(w * 1.25))
    };
    Step { ankle, turn: Quat::from_rotation_x(pitch) }
}

/// Walking, `cycle` cycles in (each `STRIDE` metres). `t` is the person's clock, for the rest of the body.
pub fn walking(cycle: f32, t: f32, carry: Carry) -> Figure {
    let a = cycle * TAU;
    // lowest with both feet down, just after a heel lands
    let bob = -0.018 * (2.0 * a - 0.6).cos();
    let hips = Vec3::new(-0.018 * (a - 0.5).sin(), 0.915 + bob, 0.0);
    // the left leg leads the cycle, and the hip goes with it
    let swing = a.cos();
    let mut p = Stance {
        hips,
        pelvis: Quat::from_rotation_y(-0.10 * swing) * Quat::from_rotation_z(0.03 * (a - 0.5).sin()) * Quat::from_rotation_x(-0.03),
        back: Quat::from_rotation_y(0.2 * swing) * Quat::from_rotation_z(-0.03 * (a - 0.5).sin()) * Quat::from_rotation_x(-0.02),
        look: Quat::from_rotation_y(-0.1 * swing) * Quat::IDENTITY.slerp(look_around(t), 0.35),
        // arms swing against the legs
        arms: [0, 1].map(|side| hanging(side, hips, 0.03 + 0.17 * swing * sign(side))),
        feet: [0, 1].map(|side| walking_foot(side, (cycle + 0.5 * side as f32).rem_euclid(1.0))),
        carrying: Carry::Nothing,
    };
    // no sip on the move
    hold(&mut p, carry, 5.0);
    p.figure()
}

/// A place to sit and type: heights over the floor, and how far in front of the seat the keys are.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Seat {
    pub height: f32,
    pub keys: Vec3,
}

/// Sitting at a desk. `busy` 1: typing, eyes on the screen, with a glance up now and then; 0: leaning
/// back, hands in the lap, looking about.
pub fn sitting(seat: Seat, t: f32, busy: f32) -> Figure {
    let breath = (t * 1.6).sin();
    let sit = |typing: bool| {
        let hips = Vec3::new(0.0, seat.height + 0.13, if typing { 0.0 } else { 0.03 });
        let lean = if typing { -0.10 } else { 0.10 };
        Stance {
            hips,
            pelvis: Quat::from_rotation_x(if typing { -0.02 } else { 0.12 }),
            back: Quat::from_rotation_x(lean + 0.012 * breath) * Quat::from_rotation_z(0.02 * (t * 0.7).sin()),
            look: if typing {
                // reading from side to side
                let reading = Quat::from_rotation_y(0.13 * (t * 1.9).sin()) * Quat::from_rotation_x(-0.12 + 0.05 * (t * 0.8).sin());
                reading.slerp(look_around(t), bump(t.rem_euclid(GLANCE_EVERY), 0.0, GLANCE))
            } else {
                look_around(t)
            },
            arms: [0, 1].map(|side| {
                let s = sign(side);
                if typing {
                    // fast taps in bursts, with a pause to think
                    let burst = smooth((t * 0.9).sin() * 2.0 + 1.4);
                    let tap = (t * 23.0 + side as f32 * 2.0).sin().max(0.0) * burst;
                    let along = 0.03 * (t * 3.1 + side as f32).sin() * burst;
                    Reach {
                        wrist: seat.keys + Vec3::new(s * 0.115 + along, 0.045 + 0.008 * tap, 0.1),
                        elbow: Vec3::new(s * 0.7, -0.7, 0.6),
                        fingers: Vec3::new(-s * 0.18, -0.12, -1.0),
                        palm: Vec3::new(-s * 0.15, -1.0, 0.0),
                        grip: 0.22 + 0.16 * (t * 29.0 + side as f32 * 2.0).sin() * burst,
                    }
                } else {
                    Reach {
                        wrist: Vec3::new(s * 0.12, seat.height + 0.22, -0.16),
                        elbow: Vec3::new(s * 0.8, -0.3, 0.6),
                        fingers: Vec3::new(-s * 0.35, -0.12, -1.0),
                        palm: Vec3::new(0.0, -1.0, 0.0),
                        grip: 0.2,
                    }
                }
            }),
            feet: [0, 1].map(|side| Step { ankle: Vec3::new(sign(side) * 0.13, ANKLE, -0.33), turn: Quat::from_rotation_y(-sign(side) * 0.12) }),
            carrying: Carry::Nothing,
        }
        .figure()
    };
    sit(false).blend(&sit(true), smooth(busy))
}

/// Looks up from the work this often, for this long (seconds).
const GLANCE_EVERY: f32 = 7.0;
const GLANCE: f32 = 1.3;

/// Writing on a board half a metre in front, at eye height. `busy` 0: standing back to think, pen down.
pub fn writing(t: f32, busy: f32) -> Figure {
    let idle = standing(t, Carry::Pen);
    // line by line, to the right and down, with a pause between lines
    let line = (t / 5.0).rem_euclid(3.0);
    let done = smooth(line.fract() * 1.25);
    // back to the start of the next line
    let back = smooth((line.fract() - 0.85) / 0.15);
    let row = line.floor();
    let next = (row + 1.0) % 3.0;
    let across = 0.02 + 0.24 * done * (1.0 - back);
    let down = 0.09 * (row + (next - row) * back);
    let scribble = if line.fract() < 0.8 { Vec2::new((t * 17.0).sin(), (t * 23.0).sin()) * 0.012 } else { Vec2::ZERO };
    let wrist = Vec3::new(across + scribble.x, 1.52 - down + scribble.y, -0.36 + 0.05 * back);
    let hips = Vec3::new(0.03, 0.952, 0.0);
    let look = Quat::from_rotation_y(-(across + 0.05) * 1.3) * Quat::from_rotation_x(-0.05 - down * 0.8);
    let p = Stance {
        hips,
        pelvis: Quat::from_rotation_z(-0.03),
        back: Quat::from_rotation_y(0.12) * Quat::from_rotation_x(-0.02 + 0.01 * (t * 1.7).sin()),
        look,
        arms: [
            hanging(0, hips, 0.03),
            Reach { wrist, elbow: Vec3::new(0.7, -0.9, 0.2), fingers: Vec3::new(-0.35, 0.55, -0.9), palm: Vec3::new(-0.75, -0.5, -0.3), grip: 0.55 },
        ],
        feet: [0, 1].map(|side| Step { ankle: Vec3::new(sign(side) * 0.125, ANKLE, 0.02), turn: Quat::from_rotation_y(-sign(side) * 0.2) }),
        carrying: Carry::Pen,
    };
    idle.blend(&p.figure(), smooth(busy))
}

// ---------------------------------------------------------------- who is where

/// What somebody does all day.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Job {
    Desk(Seat),
    Board,
    /// on their feet, waiting for the next one
    Stand(Carry),
}

/// Somebody who works at a machine: their model, and where they are in the machine's own frame.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Worker {
    pub file: &'static str,
    pub pos: Vec3,
    pub yaw: f32,
    pub job: Job,
    /// people move their own way
    pub seed: f32,
}

/// Photographed people (`rocketbox.py`), but on the web, whose memory they would fill: there it is the lighter ones
/// of `people.py`.
const fn who(photographed: &'static str, made: &'static str) -> &'static str {
    if cfg!(target_arch = "wasm32") { made } else { photographed }
}

pub(crate) const JUNIOR: &str = who("models/person_photo_junior.gltf", MADE[0]);
pub(crate) const GRADUATE: &str = who("models/person_photo_graduate.gltf", MADE[1]);
pub(crate) const INTERMEDIATE: &str = who("models/person_photo_intermediate.gltf", MADE[2]);
pub(crate) const SENIOR: &str = who("models/person_photo_senior.gltf", MADE[3]);
pub(crate) const MANAGER: &str = who("models/person_photo_manager.gltf", MADE[4]);
pub(crate) const BARISTA: &str = who("models/person_photo_barista.gltf", MADE[5]);
pub(crate) const FOUNDER: &str = who("models/person_photo_founder.gltf", MADE[6]);
/// Mr Hire looks like nobody else. He is on the street, so the web never sees him.
pub(crate) const HIRE: &str = who("models/person_photo_hire.gltf", SENIOR);
pub const FILES: [&str; 8] = [JUNIOR, GRADUATE, INTERMEDIATE, SENIOR, MANAGER, BARISTA, FOUNDER, HIRE];
/// Who the web shows, in the order of `FILES`.
pub const MADE: [&str; 7] = [
    "models/person_junior.gltf",
    "models/person_graduate.gltf",
    "models/person_intermediate.gltf",
    "models/person_senior.gltf",
    "models/person_manager.gltf",
    "models/person_barista.gltf",
    "models/person_founder.gltf",
];

/// How tall each person is, in metres (their models are checked against it).
pub const HEIGHT: f32 = 1.76;

/// The chair and the keyboard of the cubicle desk, over its carpet.
const CUBICLE: Seat = Seat { height: 0.445, keys: Vec3::new(0.0, 0.735, -0.43) };
/// A stool at a table in the bigger rooms.
const STOOL: Seat = Seat { height: 0.485, keys: Vec3::new(0.0, 0.775, -0.43) };

const fn at_desk(file: &'static str, seed: f32) -> [Worker; 1] {
    [Worker { file, pos: Vec3::new(0.0, 0.04, 0.10), yaw: 0.0, job: Job::Desk(CUBICLE), seed }]
}

pub(crate) const fn on_stool(file: &'static str, x: f32, z: f32, seed: f32) -> Worker {
    Worker { file, pos: Vec3::new(x, 0.36, z), yaw: 0.0, job: Job::Desk(STOOL), seed }
}

const fn on_foot(file: &'static str, pos: [f32; 3], yaw: f32, job: Job, seed: f32) -> [Worker; 1] {
    [Worker { file, pos: Vec3::new(pos[0], pos[1], pos[2]), yaw, job, seed }]
}

/// Where people are in a building (robots are part of its model). In one with posts these are its seats, in the
/// order they fill up; anywhere else they are part of the place, like the receptionist.
pub fn seats(t: MachineType) -> &'static [Worker] {
    use MachineType as M;
    const OFFICE: [Worker; 1] = at_desk(JUNIOR, 0.0);
    const COPILOT: [Worker; 1] = at_desk(GRADUATE, 2.2);
    const SENIOR_DESK: [Worker; 1] = at_desk(SENIOR, 3.4);
    const LABELS: [Worker; 1] = at_desk(BARISTA, 1.1);
    const STORIES: [Worker; 1] = [workplaces::PRODUCT_DEPARTMENT_POST];
    const RESEARCH: [Worker; 1] = on_foot(SENIOR, [1.05, 0.36, -1.6], 0.0, Job::Stand(Carry::Mug), 1.3);
    const BOARD: [Worker; 2] = [on_stool(MANAGER, 3.4, 0.85, 2.0), on_stool(FOUNDER, -1.4, 0.85, 4.9)];
    match t {
        M::Office => &OFFICE,
        M::CopilotDesk => &COPILOT,
        M::SeniorDesk => &SENIOR_DESK,
        M::LabelDesk => &LABELS,
        M::ProductOwner => &STORIES,
        M::AiLab => &RESEARCH,
        M::Boardroom => &BOARD,
        _ => workplaces::of(t).map_or(&[], |w| w.crew),
    }
}

/// What somebody of this level looks like.
pub fn looks(level: Level) -> &'static str {
    match level {
        Level::Junior => JUNIOR,
        Level::Intermediate => INTERMEDIATE,
        Level::Senior => SENIOR,
        Level::Staff => MANAGER,
    }
}

/// Who is in a building now: whoever was hired for its posts, one in each seat.
pub fn crew(m: &MachineEntity) -> Vec<Worker> {
    let seats = seats(m.ty);
    if building(m.ty).posts.is_none() {
        return seats.to_vec();
    }
    let staff = seats.iter().zip(&m.staff).map(|(seat, who)| Worker { file: looks(who.level), ..*seat });
    staff.chain(visitors(m.ty).iter().copied()).collect()
}

/// Who is in a building without working there: the client at a demo, and the client's nephew.
pub fn visitors(t: MachineType) -> &'static [Worker] {
    if t == MachineType::DemoRoom { &workplaces::DEMO_CLIENTS } else { &[] }
}

// ---------------------------------------------------------------- the founders

/// The two people who started this, at home in the Garage from the first day: one writes the plan on the
/// whiteboard, the other does the rounds with a coffee. They are scenery: the game knows nothing of them.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Founder {
    pub file: &'static str,
    pub pos: Vec3,
    pub yaw: f32,
    pub figure: Figure,
}

pub const FOUNDERS: [&str; 2] = [FOUNDER, SENIOR];

/// Where the round goes: a point on the floor, and how long the stop there is (0: just a corner). They
/// face `yaw` while they stop. It keeps to the aisle, where nothing can be built.
struct Stop {
    at: Vec2,
    wait: f32,
    yaw: f32,
}

const fn stop(x: f32, z: f32, wait: f32, yaw: f32) -> Stop {
    Stop { at: Vec2::new(x, z), wait, yaw }
}

const ROUND: [Stop; 8] = [
    // a word about the plan
    stop(31.6, -2.0, 14.0, 1.1),
    stop(32.8, -0.35, 0.0, 0.0),
    // back of the lounge, looking at the empty floor
    stop(39.4, -0.35, 9.0, PI),
    stop(46.0, -0.6, 0.0, 0.0),
    // the arcade
    stop(48.7, -2.1, 11.0, 0.0),
    stop(50.5, -0.6, 0.0, 0.0),
    // a refill
    stop(63.0, -1.7, 8.0, 0.0),
    stop(50.0, -0.35, 0.0, 0.0),
];

/// Seconds to turn round on the spot, and to get up to walking speed.
const TURN: f32 = 0.9;

fn turned_by(from: f32, to: f32, share: f32) -> f32 {
    let d = (to - from + PI).rem_euclid(TAU) - PI;
    from + d * smooth(share)
}

/// Where the founders are and what they do, `t` seconds into the game.
pub fn founders(t: f32) -> [Founder; 2] {
    // He writes for a while, then steps back to think about it.
    let bout = t.rem_euclid(34.0);
    let busy = smooth(bout / 1.2) * (1.0 - smooth((bout - 26.0) / 1.2));
    let writer = Founder { file: FOUNDERS[0], pos: Vec3::new(28.9, 0.0, -2.86), yaw: 0.0, figure: writing(t, busy) };

    let (at, yaw, walked, pace) = on_the_round(t);
    let still = standing(t, Carry::Mug);
    let figure = still.blend(&walking(walked / STRIDE, t, Carry::Mug), pace);
    [writer, Founder { file: FOUNDERS[1], pos: Vec3::new(at.x, 0.0, at.y), yaw, figure }]
}

/// The second founder's round: where they are, which way they face, metres walked and pace (0..1).
fn on_the_round(t: f32) -> (Vec2, f32, f32, f32) {
    let n = ROUND.len();
    // One walk from stop to stop, around the corners in between.
    let legs = || (0..n).filter(|&i| ROUND[i].wait > 0.0);
    let path = |from: usize| {
        let mut pts = vec![ROUND[from].at];
        let mut i = (from + 1) % n;
        while ROUND[i].wait == 0.0 {
            pts.push(ROUND[i].at);
            i = (i + 1) % n;
        }
        pts.push(ROUND[i].at);
        (pts, i)
    };
    let length = |pts: &[Vec2]| pts.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>();
    let heading = |a: Vec2, b: Vec2| (a.x - b.x).atan2(a.y - b.y);
    // speeds up and slows down over `TURN` seconds each
    let lasts = |metres: f32| metres / STROLL + TURN;
    let whole: f32 = legs().map(|i| ROUND[i].wait + lasts(length(&path(i).0))).sum();
    let mut left = t.rem_euclid(whole);
    for i in legs() {
        let here = &ROUND[i];
        let (pts, end) = path(i);
        if left < here.wait {
            let off = heading(pts[0], pts[1]);
            // turns to what they came for as they arrive, and towards the way out before they leave
            let yaw = turned_by(here.yaw, off, (left - (here.wait - TURN)) / TURN);
            return (here.at, yaw, 0.0, 0.0);
        }
        left -= here.wait;
        let (metres, time) = (length(&pts), lasts(length(&pts)));
        if left < time {
            let ramp = |x: f32| if x < TURN { x * x / (2.0 * TURN) } else { x - TURN / 2.0 };
            let walked = if left < time / 2.0 { STROLL * ramp(left) } else { metres - STROLL * ramp(time - left) };
            let pace = (left.min(time - left) / TURN).min(1.0);
            // round corners: look a step ahead along the path
            let along = |mut d: f32| {
                for w in pts.windows(2) {
                    let l = w[0].distance(w[1]);
                    if d <= l {
                        return w[0].lerp(w[1], d / l);
                    }
                    d -= l;
                }
                pts[pts.len() - 1]
            };
            let (behind, ahead) = (along((walked - 0.6).max(0.0)), along((walked + 0.6).min(metres)));
            let at = behind.lerp(ahead, 0.5).lerp(along(walked), if walked < 0.6 || metres - walked < 0.6 { 1.0 } else { 0.0 });
            let yaw = turned_by(heading(behind, ahead), ROUND[end].yaw, (left - (time - TURN)) / TURN);
            return (at, yaw, walked, smooth(pace));
        }
        left -= time;
    }
    (ROUND[0].at, ROUND[0].yaw, 0.0, 0.0)
}
