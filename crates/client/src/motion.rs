//! How things move: what every machine, belt and person does with its moving parts, decided from the
//! sim's own reports (`machine_speed`, `cycle_progress`, stalls and deliveries). Nothing here changes
//! the game, and nothing here is about an engine: the adapter asks for the pose of each part and
//! draws it.
//!
//! The parts are nodes of the Blender models (`crates/game3d/models/build.py`, `with part("move_...")`);
//! `rig` says how each one moves. People have a skeleton instead: `people` makes their poses, and here
//! is who does what. Time is the sim's: a pause stops everything, and a faster game moves faster.

use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

use autonation_sim::config::{BELT_TIERS, TICKS_PER_SECOND};
use autonation_sim::entities::size_of;
use autonation_sim::inspect::cycle_progress;
use autonation_sim::types::StallReason;
use autonation_sim::{Entity, MachineType, Sim};
use glam::{Quat, Vec3};

use crate::room;
use crate::people::{self, Carry, Figure, Job, bump, look_around, smooth};
use crate::scene::{self, footprint_centre, yaw_of};

/// Where a moving part is, relative to how the model was made: turned around its pivot, shifted (metres,
/// in the frame of the part it is attached to) and scaled. A part that is not `shown` is not drawn: lights
/// that are off, and things that aren't there yet.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pose {
    pub turn: Quat,
    pub shift: Vec3,
    pub scale: Vec3,
    pub shown: bool,
}

impl Pose {
    pub const REST: Pose = Pose { turn: Quat::IDENTITY, shift: Vec3::ZERO, scale: Vec3::ONE, shown: true };

    fn turned(turn: Quat) -> Pose {
        Pose { turn, ..Pose::REST }
    }
    fn shifted(shift: Vec3) -> Pose {
        Pose { shift, ..Pose::REST }
    }
    fn shown(shown: bool) -> Pose {
        Pose { shown, ..Pose::REST }
    }
}

/// One way of moving. `hz` counts per second of work at full speed, so a machine short of power
/// slows down and a stopped one stands still. `cycles` is how many work cycles one movement takes.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Move {
    /// turns round and round
    Spin { axis: Vec3, hz: f32 },
    /// rocks to and fro by up to `angle`; comes to rest when the work stops
    Swing { axis: Vec3, angle: f32, hz: f32 },
    /// an endless row (coal on a conveyor): moves on by one gap, then starts over unseen
    Row { gap: Vec3, hz: f32 },
    /// goes out by `by` and comes back
    Stroke { by: Vec3, cycles: f32 },
    /// thrown up by `by`, turning once, as a cycle ends
    Toss { by: Vec3 },
    /// a door that opens as a cycle ends, to let out what was made
    Door { angle: f32 },
    /// a shutter that rolls up as a cycle ends
    Shutter,
    /// there from `from` of the way through the cycle until it ends
    During { from: f32, to: f32 },
    /// lit while the machine works
    Lit,
    /// blinks while the machine works: on for `share` of the time
    Blink { hz: f32, share: f32, phase: f32 },
    /// fire and electric arcs: flares up and down, gone when the work stops
    Flicker,
    /// lights up on a delivery
    Alight,
    /// swings away on a delivery, and back
    Aside { axis: Vec3, angle: f32 },
    /// rocks on its wheels on a delivery
    Shake,
    /// a robot's upper body: into the work, or leaning back when there is none
    Body { seed: f32 },
    /// looks at the work with a glance up now and then; with nothing to do, looks around
    Head { seed: f32 },
    /// a hand on a keyboard
    Hand { seed: f32 },
    /// a small animal that runs in circles, faster while people are after it
    Scurry { seed: f32 },
}

/// A moving part of a model: the name of its node, and how it moves.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Joint {
    pub node: &'static str,
    pub moves: Move,
}

pub(crate) const fn j(node: &'static str, moves: Move) -> Joint {
    Joint { node, moves }
}

pub(crate) const fn blink(node: &'static str, hz: f32, share: f32, phase: f32) -> Joint {
    j(node, Move::Blink { hz, share, phase })
}

const fn line(node: &'static str, k: u32) -> Joint {
    j(node, Move::During { from: 0.04 + 0.15 * k as f32, to: 1.0 })
}

/// A screen: on while the machine works, with a line more for every sixth of the cycle.
macro_rules! screen {
    ($who:literal) => {
        [
            j(concat!("move_screen", $who), Move::Lit),
            line(concat!("move_line_0", $who), 0),
            line(concat!("move_line_1", $who), 1),
            line(concat!("move_line_2", $who), 2),
            line(concat!("move_line_3", $who), 3),
            line(concat!("move_line_4", $who), 4),
            line(concat!("move_line_5", $who), 5),
        ]
    };
}

pub(crate) const SCREEN: [Joint; 7] = screen!("");
const SCREEN_2: [Joint; 7] = screen!("_2");
pub(crate) const SCREEN_A: [Joint; 7] = screen!("_a");
pub(crate) const SCREEN_B: [Joint; 7] = screen!("_b");
const SCREEN_C: [Joint; 7] = screen!("_c");
const SCREEN_D: [Joint; 7] = screen!("_d");

/// A robot at a keyboard. Two at one table have a `seed` each, or they would nod together.
macro_rules! robot {
    ($who:literal, $seed:literal) => {
        [
            j(concat!("move_body", $who), Move::Body { seed: $seed }),
            j(concat!("move_head", $who), Move::Head { seed: $seed }),
            j(concat!("move_arm_l", $who), Move::Hand { seed: $seed }),
            j(concat!("move_arm_r", $who), Move::Hand { seed: $seed + 0.5 }),
            j(concat!("move_eyes", $who), Move::Lit),
            blink(concat!("move_beacon", $who), 0.8, 0.5, $seed),
        ]
    };
}

pub(crate) const ROBOT: [Joint; 6] = robot!("", 0.0);
const ROBOT_A: [Joint; 6] = robot!("_a", 0.1);
const ROBOT_B: [Joint; 6] = robot!("_b", 0.37);
const ROBOT_C: [Joint; 6] = robot!("_c", 0.62);
const ROBOT_D: [Joint; 6] = robot!("_d", 0.85);
pub(crate) const LEDS: [Joint; 3] =
    [blink("move_led_0", 2.3, 0.6, 0.1), blink("move_led_1", 3.1, 0.5, 0.4), blink("move_led_2", 1.7, 0.7, 0.8)];

/// What stands behind a belt works on many small things a second, too quick to show one by one: its screen
/// just stays busy.
const BUSY_SCREEN: [Joint; 7] = [
    j("move_screen", Move::Lit),
    blink("move_line_0", 0.4, 0.9, 0.0),
    blink("move_line_1", 0.7, 0.7, 0.2),
    blink("move_line_2", 0.5, 0.8, 0.5),
    blink("move_line_3", 0.9, 0.6, 0.1),
    blink("move_line_4", 0.6, 0.7, 0.7),
    blink("move_line_5", 0.8, 0.5, 0.4),
];

/// The coal on the generator's conveyor and on the mine's chute lies 0.12 of its length apart
/// (metres, in the model's space).
const CONVEYOR_GAP: Vec3 = Vec3::new(0.0, 0.48, 0.504);
const CHUTE_GAP: Vec3 = Vec3::new(0.0, -0.252, -0.384);
/// And on the turbine hall's steep ones, 0.14 of it.
const HOIST_GAP: Vec3 = Vec3::new(0.0, 0.532, -0.098);

/// The boxes on the shipping dock's conveyor.
const PARCEL_GAP: Vec3 = Vec3::new(0.0, 0.0, -0.9);

/// The trays of a belt lift hang this far apart.
const TRAY_GAP: Vec3 = Vec3::new(0.0, 1.2, 0.0);
/// The pulse that goes along a riser's or a trunk line's cables, away from the cabinet.
const RINGS: [Joint; 3] =
    [blink("move_ring_0", 0.6, 0.4, 0.66), blink("move_ring_1", 0.6, 0.4, 0.33), blink("move_ring_2", 0.6, 0.4, 0.0)];

/// How far the two leaves of a door open, outwards.
const DOOR: f32 = 1.35;

/// The moving parts of a building's model.
pub fn rig(t: MachineType) -> Vec<Joint> {
    use MachineType as M;
    let parts: &[&[Joint]] = match t {
        M::Generator => &[
            &[
                j("move_rotor", Move::Spin { axis: Vec3::X, hz: 0.8 }),
                j("move_vent_0", Move::Spin { axis: Vec3::Y, hz: 0.9 }),
                j("move_vent_1", Move::Spin { axis: Vec3::Y, hz: 1.1 }),
                j("move_vent_2", Move::Spin { axis: Vec3::Y, hz: 0.7 }),
                j("move_coal", Move::Row { gap: CONVEYOR_GAP, hz: 1.2 }),
                j("move_fire", Move::Flicker),
                blink("move_led_0", 0.5, 0.9, 0.0),
                blink("move_led_1", 1.3, 0.5, 0.3),
                blink("move_led_2", 0.35, 0.15, 0.6),
            ],
            &SCREEN,
        ],
        M::CoalMine => &[&[
            j("move_sheave", Move::Spin { axis: Vec3::X, hz: 0.7 }),
            j("move_skip", Move::Stroke { by: Vec3::new(0.0, 3.9, 0.0), cycles: 4.0 }),
            j("move_coal", Move::Row { gap: CHUTE_GAP, hz: 1.6 }),
        ]],
        M::DataMine => &[&[
            j("move_drill", Move::Spin { axis: Vec3::Y, hz: 0.9 }),
            j("move_ram", Move::Stroke { by: Vec3::new(0.0, -3.6, 0.0), cycles: 3.0 }),
            blink("move_ring_0", 0.6, 0.55, 0.0),
            blink("move_ring_1", 0.6, 0.55, 0.85),
            blink("move_ring_2", 0.6, 0.55, 0.7),
            blink("move_ring_3", 0.6, 0.55, 0.55),
        ]],
        M::Server => &[
            &[
                j("move_fan_0", Move::Spin { axis: Vec3::Y, hz: 1.6 }),
                j("move_fan_1", Move::Spin { axis: Vec3::Y, hz: 1.7 }),
                j("move_fan_2", Move::Spin { axis: Vec3::Y, hz: 1.5 }),
                j("move_fan_3", Move::Spin { axis: Vec3::Y, hz: 1.8 }),
                j("move_fan_4", Move::Spin { axis: Vec3::Y, hz: 1.7 }),
                j("move_fan_5", Move::Spin { axis: Vec3::Y, hz: 1.5 }),
                j("move_fan_6", Move::Spin { axis: Vec3::Y, hz: 1.8 }),
                j("move_fan_7", Move::Spin { axis: Vec3::Y, hz: 1.6 }),
                j("move_front_0", Move::Spin { axis: Vec3::Z, hz: 1.3 }),
                j("move_front_1", Move::Spin { axis: Vec3::Z, hz: 1.4 }),
                blink("move_leds_0", 3.7, 0.6, 0.0),
                blink("move_leds_1", 2.9, 0.7, 0.2),
                blink("move_leds_2", 5.3, 0.5, 0.5),
                blink("move_leds_3", 1.9, 0.8, 0.7),
                blink("move_leds_4", 0.9, 0.9, 0.4),
            ],
            &SCREEN,
        ],
        M::Office | M::LabelDesk => &[&SCREEN],
        M::SeniorDesk => &[&SCREEN, &SCREEN_2, &[j("move_quiet", Move::Lit)]],
        M::CopilotDesk => &[&SCREEN, &[j("move_bot", Move::Head { seed: 3.1 })]],
        M::Coder | M::Reviewer => &[&ROBOT, &LEDS, &SCREEN],
        M::Assembler => &[&[
            j("move_shutter", Move::Shutter),
            j("move_arm", Move::Swing { axis: Vec3::Y, angle: 0.2, hz: 0.23 }),
            j("move_fore", Move::Swing { axis: Vec3::Z, angle: 0.05, hz: 0.61 }),
            blink("move_spark", 6.0, 0.35, 0.0),
            j("move_fan_0", Move::Spin { axis: Vec3::Y, hz: 1.2 }),
            j("move_fan_1", Move::Spin { axis: Vec3::Y, hz: 1.3 }),
        ]],
        M::ShipIt => &[&[
            // boxes roll out all day; with every delivery the truck rocks and its lights come on
            j("move_truck", Move::Shake),
            j("move_flash", Move::Alight),
            j("move_shutter", Move::Shutter),
            j("move_boxes", Move::Row { gap: PARCEL_GAP, hz: 0.5 }),
            blink("move_beacon", 0.7, 0.5, 0.0),
        ]],
        M::Trash => &[&[j("move_lid", Move::Aside { axis: Vec3::X, angle: 1.1 })]],
        M::University => &[&[
            j("move_door_l", Move::Door { angle: -DOOR }),
            j("move_door_r", Move::Door { angle: DOOR }),
            j("move_cap", Move::Toss { by: Vec3::new(0.0, 1.6, 0.0) }),
        ]],
        M::ProductOwner => &[&[
            j("move_note_0", Move::During { from: 0.2, to: 1.0 }),
            j("move_note_1", Move::During { from: 0.4, to: 1.0 }),
            j("move_note_2", Move::During { from: 0.6, to: 1.0 }),
            j("move_note_3", Move::During { from: 0.8, to: 1.0 }),
        ]],
        M::BugBash => &[
            &SCREEN_A,
            &SCREEN_B,
            &[
                j("move_zap", Move::Flicker),
                j("move_bug_0", Move::Scurry { seed: 0.3 }),
                j("move_bug_1", Move::Scurry { seed: 1.9 }),
                j("move_bug_2", Move::Scurry { seed: 3.3 }),
                j("move_bug_3", Move::Scurry { seed: 4.4 }),
                j("move_bug_4", Move::Scurry { seed: 5.8 }),
            ],
        ],
        M::Hackathon => &[&SCREEN_A, &SCREEN_B],
        M::CoffeeMachine => &[&[
            j("move_needle_0", Move::Swing { axis: Vec3::Z, angle: 0.9, hz: 0.4 }),
            j("move_needle_1", Move::Swing { axis: Vec3::Z, angle: 0.7, hz: 0.55 }),
            j("move_pour", Move::During { from: 0.15, to: 0.8 }),
        ]],
        // the lights over the gates take turns, as the belts do
        M::Splitter => &[&[
            j("move_pointer", Move::Spin { axis: Vec3::Y, hz: 0.5 }),
            blink("move_led_0", 0.5, 0.33, 0.0),
            blink("move_led_1", 0.5, 0.33, 0.67),
            blink("move_led_2", 0.5, 0.33, 0.33),
        ]],
        M::Merger => &[&[
            j("move_roller_a", Move::Spin { axis: Vec3::X, hz: 0.6 }),
            j("move_roller_b", Move::Spin { axis: Vec3::X, hz: -0.6 }),
            blink("move_led_0", 0.5, 0.33, 0.0),
            blink("move_led_1", 0.5, 0.33, 0.67),
            blink("move_led_2", 0.5, 0.33, 0.33),
        ]],
        M::FilterSplitter => &[&[
            j("move_ring", Move::Lit),
            j("move_scan", Move::Stroke { by: Vec3::new(0.0, 1.5, 0.0), cycles: 4.0 }),
            blink("move_led_0", 0.8, 0.5, 0.0),
        ]],
        // the basin fills and empties; the green light is the way straight on
        M::OverflowSplitter => &[&[
            j("move_level", Move::Stroke { by: Vec3::new(0.0, 0.07, 0.0), cycles: 6.0 }),
            blink("move_led_0", 0.6, 0.7, 0.0),
            blink("move_led_1", 0.6, 0.3, 0.0),
            blink("move_led_2", 0.6, 0.3, 0.5),
        ]],
        // it types, reports pile up on the wall, and its rings go out to everybody around
        M::Manager => &[&ROBOT, &SCREEN, &RINGS, &[
            j("move_report_0", Move::During { from: 0.05, to: 1.0 }),
            j("move_report_1", Move::During { from: 0.2, to: 1.0 }),
            j("move_report_2", Move::During { from: 0.35, to: 1.0 }),
            j("move_report_3", Move::During { from: 0.5, to: 1.0 }),
            j("move_report_4", Move::During { from: 0.65, to: 1.0 }),
            j("move_report_5", Move::During { from: 0.8, to: 1.0 }),
            j("move_clock_long", Move::Spin { axis: Vec3::Z, hz: -0.1 }),
            j("move_clock_short", Move::Spin { axis: Vec3::Z, hz: -0.008 }),
        ]],
        M::Swarm => &[
            &ROBOT_A, &ROBOT_B, &ROBOT_C, &ROBOT_D, &SCREEN_A, &SCREEN_B, &SCREEN_C, &SCREEN_D, &LEDS,
            &[j("move_core", Move::Lit), j("move_ring_0", Move::Spin { axis: Vec3::Y, hz: 0.25 })],
        ],
        // the other half goes on, and one more promise is kept
        M::Finisher => &[&ROBOT, &BUSY_SCREEN, &[
            j("move_lid", Move::Stroke { by: Vec3::new(0.0, -0.77, 0.0), cycles: 5.0 }),
            blink("move_note_0", 0.1, 0.9, 0.9),
            blink("move_note_1", 0.1, 0.8, 0.8),
            blink("move_note_2", 0.1, 0.7, 0.7),
            blink("move_note_3", 0.1, 0.6, 0.6),
            blink("move_note_4", 0.1, 0.5, 0.5),
            blink("move_note_5", 0.1, 0.4, 0.4),
            blink("move_led_0", 1.1, 0.5, 0.0),
            blink("move_led_1", 1.7, 0.6, 0.3),
            blink("move_led_2", 0.9, 0.7, 0.6),
            blink("move_led_3", 1.4, 0.5, 0.8),
        ]],
        // two tonnes of approval; the red light is on most of the day
        M::ComplianceDesk => &[&ROBOT, &BUSY_SCREEN, &[
            j("move_stamp", Move::Stroke { by: Vec3::new(0.0, -0.9, 0.0), cycles: 5.0 }),
            blink("move_led_0", 0.4, 0.2, 0.0),
            blink("move_led_1", 0.4, 0.8, 0.8),
        ]],
        // the gears turn each other for no reason, and the razor comes down
        M::Simplifier => &[&ROBOT, &BUSY_SCREEN, &LEDS, &[
            j("move_gear_0", Move::Spin { axis: Vec3::Z, hz: 0.15 }),
            j("move_gear_1", Move::Spin { axis: Vec3::Z, hz: -0.19 }),
            j("move_gear_2", Move::Spin { axis: Vec3::Z, hz: 0.18 }),
            j("move_gear_3", Move::Spin { axis: Vec3::Z, hz: -0.2 }),
            j("move_gear_4", Move::Spin { axis: Vec3::Z, hz: -0.22 }),
            j("move_blade", Move::Swing { axis: Vec3::Z, angle: 0.45, hz: 0.4 }),
        ]],
        M::TurbineHall => &[&SCREEN, &[
            j("move_rotor", Move::Spin { axis: Vec3::X, hz: 1.1 }),
            j("move_coal_0", Move::Row { gap: HOIST_GAP, hz: 1.4 }),
            j("move_coal_1", Move::Row { gap: HOIST_GAP, hz: 1.6 }),
            j("move_fire_0", Move::Flicker),
            j("move_fire_1", Move::Flicker),
            j("move_fire_2", Move::Flicker),
            j("move_fire_3", Move::Flicker),
            blink("move_led_0", 0.5, 0.9, 0.0),
            blink("move_led_1", 1.3, 0.5, 0.3),
            blink("move_led_2", 0.35, 0.7, 0.6),
        ]],
        M::GpuHall => &[&SCREEN, &[
            j("move_fan_0", Move::Spin { axis: Vec3::Y, hz: 1.2 }),
            j("move_fan_1", Move::Spin { axis: Vec3::Y, hz: 1.3 }),
            j("move_fan_2", Move::Spin { axis: Vec3::Y, hz: 1.1 }),
            j("move_fan_3", Move::Spin { axis: Vec3::Y, hz: 1.25 }),
            j("move_fan_4", Move::Spin { axis: Vec3::Y, hz: 1.15 }),
            j("move_fan_5", Move::Spin { axis: Vec3::Y, hz: 1.35 }),
            blink("move_leds_0", 3.7, 0.6, 0.0),
            blink("move_leds_1", 2.9, 0.7, 0.2),
            blink("move_leds_2", 5.3, 0.5, 0.5),
            blink("move_leds_3", 1.9, 0.8, 0.7),
            blink("move_leds_4", 0.9, 0.9, 0.4),
            blink("move_leds_5", 4.3, 0.6, 0.9),
        ]],
        M::BeltLift | M::BeltLiftExit => &[&[
            j("move_trays", Move::Row { gap: TRAY_GAP, hz: 0.7 }),
            j("move_motor_0", Move::Spin { axis: Vec3::X, hz: 1.4 }),
            j("move_motor_1", Move::Spin { axis: Vec3::X, hz: -1.4 }),
            blink("move_led_0", 0.7, 0.6, 0.0),
            blink("move_led_1", 0.7, 0.4, 0.4),
        ]],
        // the lights run the way the belt does
        M::BeltBridge | M::BeltBridgeExit => &[&[
            j("move_roller_0", Move::Spin { axis: Vec3::X, hz: 0.6 }),
            j("move_roller_1", Move::Spin { axis: Vec3::X, hz: 0.6 }),
            blink("move_led_0", 0.6, 0.3, 0.75),
            blink("move_led_1", 0.6, 0.3, 0.5),
            blink("move_led_2", 0.6, 0.3, 0.25),
            blink("move_led_3", 0.6, 0.3, 0.0),
        ]],
        M::PowerRiser | M::PowerTrunk => &[&RINGS, &[
            j("move_needle_0", Move::Swing { axis: Vec3::Z, angle: 0.7, hz: 0.3 }),
            j("move_needle_1", Move::Swing { axis: Vec3::Z, angle: 0.5, hz: 0.45 }),
        ]],
        M::ComputeRiser | M::ComputeTrunk => &[&RINGS, &[
            blink("move_leds_0", 3.1, 0.6, 0.0),
            blink("move_leds_1", 2.3, 0.7, 0.3),
            blink("move_leds_2", 4.3, 0.5, 0.6),
        ]],
        // the core's rings turn, and a head puts a chip on the carton halfway through
        M::AiLab => &[
            &[
                j("move_core", Move::Flicker),
                j("move_ring_0", Move::Spin { axis: Vec3::Y, hz: 0.22 }),
                j("move_ring_1", Move::Spin { axis: Vec3::Y, hz: -0.35 }),
                j("move_head_tool", Move::Stroke { by: Vec3::new(0.0, -0.17, 0.0), cycles: 1.0 }),
                j("move_chip", Move::During { from: 0.5, to: 1.0 }),
                j("move_fan_0", Move::Spin { axis: Vec3::Y, hz: 1.2 }),
                j("move_fan_1", Move::Spin { axis: Vec3::Y, hz: 1.3 }),
                blink("move_led_0", 3.3, 0.6, 0.0),
                blink("move_led_1", 2.1, 0.7, 0.3),
                blink("move_led_2", 4.7, 0.5, 0.6),
            ],
            &SCREEN,
        ],
        // sockets light up in turns, and the new plug goes into its adapter once a cycle
        M::IntegrationDesk => &[
            &[
                blink("move_led_0", 1.7, 0.6, 0.0),
                blink("move_led_1", 2.6, 0.5, 0.3),
                blink("move_led_2", 0.9, 0.7, 0.6),
                blink("move_led_3", 3.4, 0.5, 0.1),
                j("move_plug", Move::Stroke { by: Vec3::new(0.0, -0.18, 0.0), cycles: 1.0 }),
            ],
            &SCREEN_A,
            &SCREEN_B,
        ],
        // the head runs down the glass, and leaves a row of icons behind it
        M::AppStudio => &[
            &[
                j("move_glass", Move::Lit),
                j("move_head_tool", Move::Stroke { by: Vec3::new(0.0, -3.0, 0.0), cycles: 1.0 }),
                j("move_icons_0", Move::During { from: 0.1, to: 1.0 }),
                j("move_icons_1", Move::During { from: 0.2, to: 1.0 }),
                j("move_icons_2", Move::During { from: 0.3, to: 1.0 }),
                j("move_icons_3", Move::During { from: 0.4, to: 1.0 }),
                j("move_icons_4", Move::During { from: 0.5, to: 1.0 }),
            ],
            &SCREEN_A,
            &SCREEN_B,
        ],
        // the ring passes over the block, the reels turn, and the report comes out at the end
        M::EvalBench => &[&[
            j("move_scan", Move::Stroke { by: Vec3::new(-1.5, 0.0, 0.0), cycles: 1.0 }),
            j("move_needle", Move::Swing { axis: Vec3::Z, angle: 0.9, hz: 0.7 }),
            blink("move_led_0", 0.6, 0.2, 0.75),
            blink("move_led_1", 0.6, 0.7, 0.0),
            j("move_reel_0", Move::Spin { axis: Vec3::Z, hz: 0.7 }),
            j("move_reel_1", Move::Spin { axis: Vec3::Z, hz: 0.9 }),
            j("move_reel_2", Move::Spin { axis: Vec3::Z, hz: -0.6 }),
            j("move_reel_3", Move::Spin { axis: Vec3::Z, hz: 1.1 }),
            j("move_reel_4", Move::Spin { axis: Vec3::Z, hz: 0.8 }),
            j("move_reel_5", Move::Spin { axis: Vec3::Z, hz: -0.9 }),
            blink("move_bars_0", 1.9, 0.6, 0.0),
            blink("move_bars_1", 1.4, 0.6, 0.4),
            j("move_sheet", Move::Lit),
        ]],
        // a pulse climbs the login column, the map lights up node by node, the dish looks for customers
        M::PlatformTeam => &[
            &[
                blink("move_ring_0", 0.7, 0.4, 0.0),
                blink("move_ring_1", 0.7, 0.4, 0.8),
                blink("move_ring_2", 0.7, 0.4, 0.6),
                blink("move_ring_3", 0.7, 0.4, 0.4),
                blink("move_node_0", 0.8, 0.8, 0.0),
                blink("move_node_1", 1.1, 0.7, 0.3),
                blink("move_node_2", 0.5, 0.8, 0.6),
                j("move_dish", Move::Swing { axis: Vec3::Y, angle: 1.1, hz: 0.08 }),
                blink("move_beacon", 0.7, 0.5, 0.0),
            ],
            &SCREEN_A,
            &SCREEN_B,
            &SCREEN_C,
        ],
        // the ram comes down on the binders, and one line of them is left
        M::Summarizer => &[&[
            j("move_ram", Move::Stroke { by: Vec3::new(0.0, -0.66, 0.0), cycles: 1.0 }),
            j("move_line", Move::Lit),
            j("move_drive", Move::During { from: 0.5, to: 1.0 }),
            blink("move_led_0", 1.0, 0.6, 0.0),
            blink("move_led_1", 2.3, 0.5, 0.3),
            blink("move_led_2", 1.6, 0.7, 0.6),
        ]],
        // the model lifts its weights, one side and then the other, while the loss comes down
        M::FineTuningRig => &[&[
            j("move_core", Move::Flicker),
            j("move_ring_0", Move::Spin { axis: Vec3::Y, hz: 0.16 }),
            j("move_ring_1", Move::Spin { axis: Vec3::Y, hz: -0.23 }),
            j("move_weights_0", Move::Stroke { by: Vec3::new(0.0, 2.4, 0.0), cycles: 0.05 }),
            j("move_weights_1", Move::Stroke { by: Vec3::new(0.0, 2.4, 0.0), cycles: 0.0625 }),
            j("move_slider_0", Move::Stroke { by: Vec3::new(0.0, 0.034, 0.24), cycles: 0.21 }),
            j("move_slider_1", Move::Stroke { by: Vec3::new(0.0, 0.028, 0.2), cycles: 0.13 }),
            j("move_slider_2", Move::Stroke { by: Vec3::new(0.0, 0.034, 0.24), cycles: 0.34 }),
            j("move_slider_3", Move::Stroke { by: Vec3::new(0.0, 0.02, 0.14), cycles: 0.09 }),
            j("move_glass", Move::Lit),
            j("move_loss_0", Move::During { from: 0.05, to: 1.0 }),
            j("move_loss_1", Move::During { from: 0.3, to: 1.0 }),
            j("move_loss_2", Move::During { from: 0.55, to: 1.0 }),
            j("move_loss_3", Move::During { from: 0.8, to: 1.0 }),
            blink("move_led_0", 3.3, 0.6, 0.0),
            blink("move_led_1", 2.1, 0.7, 0.3),
            blink("move_led_2", 4.7, 0.5, 0.6),
        ]],
        // the company goes up floor by floor, the chart goes up with it, and the bell rings on the sale
        M::Boardroom => &[
            &[
                j("move_body", Move::Body { seed: 0.3 }),
                j("move_head", Move::Head { seed: 0.7 }),
                j("move_arm_l", Move::Hand { seed: 0.2 }),
                j("move_arm_r", Move::Hand { seed: 0.6 }),
                j("move_eyes", Move::Lit),
                blink("move_beacon", 0.8, 0.5, 0.0),
                j("move_floor_0", Move::During { from: 0.1, to: 1.0 }),
                j("move_floor_1", Move::During { from: 0.28, to: 1.0 }),
                j("move_floor_2", Move::During { from: 0.46, to: 1.0 }),
                j("move_floor_3", Move::During { from: 0.64, to: 1.0 }),
                j("move_floor_4", Move::During { from: 0.82, to: 1.0 }),
                j("move_glass", Move::Lit),
                j("move_bars_0", Move::During { from: 0.05, to: 1.0 }),
                j("move_bars_1", Move::During { from: 0.3, to: 1.0 }),
                j("move_bars_2", Move::During { from: 0.55, to: 1.0 }),
                j("move_bars_3", Move::During { from: 0.8, to: 1.0 }),
                j("move_bell", Move::Aside { axis: Vec3::Z, angle: 0.7 }),
            ],
            &SCREEN_A,
            &SCREEN_B,
        ],
        // one more application lands on the pile
        M::InTray => &[&[j("move_sheet", Move::Toss { by: Vec3::new(0.0, 0.14, 0.0) })]],
        // cards leave the board one by one, and there are always more
        M::CardWall => &[&[
            j("move_note_0", Move::During { from: 0.0, to: 0.2 }),
            j("move_note_1", Move::During { from: 0.0, to: 0.4 }),
            j("move_note_2", Move::During { from: 0.0, to: 0.6 }),
            j("move_note_3", Move::During { from: 0.0, to: 0.8 }),
        ]],
        M::OutTray => &[&[j("move_bell", Move::Aside { axis: Vec3::Z, angle: 0.3 }), j("move_beacon", Move::Alight)]],
        M::PowerStrip => &[&[
            blink("move_led_0", 0.4, 0.95, 0.0),
            blink("move_led_1", 0.3, 0.9, 0.3),
            blink("move_led_2", 0.5, 0.92, 0.6),
            blink("move_led_3", 1.7, 0.5, 0.1),
        ]],
        M::Router => &[&[
            blink("move_led_0", 0.3, 0.95, 0.0),
            blink("move_led_1", 2.9, 0.6, 0.2),
            blink("move_led_2", 4.1, 0.5, 0.4),
            blink("move_led_3", 1.9, 0.7, 0.6),
            blink("move_led_4", 3.3, 0.5, 0.8),
        ]],
        M::MatchingDesk => &[&[j("move_stamp", Move::Stroke { by: Vec3::new(0.0, -0.15, 0.0), cycles: 1.0 })]],
        M::ScreeningBot => &[&[
            j("move_body", Move::Body { seed: 0.4 }),
            j("move_head", Move::Head { seed: 0.4 }),
            j("move_eyes", Move::Lit),
            blink("move_beacon", 0.8, 0.5, 0.0),
            j("move_scan", Move::Stroke { by: Vec3::new(0.0, 0.0, 0.26), cycles: 1.0 }),
        ]],
        // it dials, and the receiver jumps while it rings
        M::ReferencePhone => &[&[
            j("move_dial", Move::Swing { axis: Vec3::Z, angle: 1.3, hz: 0.45 }),
            j("move_receiver", Move::Swing { axis: Vec3::Z, angle: 0.035, hz: 7.0 }),
            blink("move_led_0", 0.7, 0.5, 0.0),
        ]],
        M::Shredder => &[&[j("move_sheet", Move::Alight)]],
        M::SortingTray => &[&[
            j("move_pointer", Move::Spin { axis: Vec3::Y, hz: 0.5 }),
            blink("move_led_0", 0.5, 0.33, 0.0),
            blink("move_led_1", 0.5, 0.33, 0.67),
            blink("move_led_2", 0.5, 0.33, 0.33),
        ]],
        M::JoiningTray => &[&[
            j("move_roller_a", Move::Spin { axis: Vec3::X, hz: 0.6 }),
            j("move_roller_b", Move::Spin { axis: Vec3::X, hz: -0.6 }),
            blink("move_led_0", 0.5, 0.33, 0.0),
            blink("move_led_1", 0.5, 0.33, 0.67),
            blink("move_led_2", 0.5, 0.33, 0.33),
        ]],
    };
    parts.concat()
}

/// What comes out of a chimney or a cup.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Fume {
    Smoke,
    Steam,
}

/// A place on a model that gives off smoke or steam while the machine works (or on a delivery).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Vent {
    pub fume: Fume,
    /// metres, in the model's space
    pub at: Vec3,
    /// width of a puff as it leaves, and how much it grows
    pub size: f32,
    pub grow: f32,
    /// metres it rises, and seconds it lasts
    pub rise: f32,
    pub life: f32,
    /// puffs a second at full speed
    pub rate: f32,
    /// pushed out sideways, in metres
    pub out: Vec3,
    pub on_delivery: bool,
}

const fn vent(fume: Fume, at: [f32; 3], size: f32, rise: f32, life: f32, rate: f32) -> Vent {
    Vent { fume, at: Vec3::new(at[0], at[1], at[2]), size, grow: size * 2.2, rise, life, rate, out: Vec3::ZERO, on_delivery: false }
}

const fn exhaust(x: f32, z: f32, out: Vec3) -> Vent {
    Vent {
        fume: Fume::Steam,
        at: Vec3::new(x, 0.8, z),
        size: 0.7,
        grow: 1.6,
        rise: 0.9,
        life: 1.8,
        rate: 7.0,
        out,
        on_delivery: true,
    }
}

const fn stack(x: f32) -> Vent {
    Vent { grow: 4.2, ..vent(Fume::Smoke, [x, 10.0, 1.9], 1.1, 9.0, 8.0, 3.5) }
}
const STACKS: [Vent; 2] = [stack(-1.5), stack(1.5)];
const FOUR_STACKS: [Vent; 4] = [stack(-4.5), stack(-1.5), stack(1.5), stack(4.5)];
const ESPRESSO: [Vent; 2] = [vent(Fume::Steam, [-0.6, 1.55, 0.5], 0.14, 0.7, 1.4, 5.0), vent(Fume::Steam, [1.4, 1.55, 0.5], 0.14, 0.7, 1.4, 4.0)];
/// The truck at the shipping dock, from under its side.
const EXHAUST: [Vent; 1] = [Vent { size: 0.3, grow: 0.8, rate: 5.0, ..exhaust(-0.85, -2.3, Vec3::new(0.7, 0.0, 0.0)) }];

pub fn vents(t: MachineType) -> &'static [Vent] {
    match t {
        MachineType::Generator => &STACKS,
        MachineType::TurbineHall => &FOUR_STACKS,
        MachineType::CoffeeMachine => &ESPRESSO,
        MachineType::ShipIt => &EXHAUST,
        _ => &[],
    }
}

/// A puff of smoke or steam to draw, in the world.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Puff {
    pub fume: Fume,
    pub pos: Vec3,
    pub size: f32,
    /// 1 is as thick as it gets, 0 is gone
    pub thick: f32,
    /// turned in the picture by this, so no two look the same
    pub turn: f32,
}

/// Seconds a machine takes to get up to speed or to come to rest.
const SPIN_UP: f32 = 0.7;
/// Seconds of work that count as a cycle for a machine that has none.
const CLOCK_CYCLE: f32 = 6.0;
/// Seconds the show after a delivery goes on; new deliveries keep it going.
const DELIVERY: f32 = 1.4;
/// People are never quite still: seconds between glances up from the work, and how long one lasts.
const GLANCE_EVERY: f32 = 7.0;
const GLANCE: f32 = 1.3;
/// Smoke that would gather under the Garage's roof leaves above it instead, through the flues that
/// `models::fittings` adds: this is how high they end.
pub const FLUE_TOP: f32 = room::ROOF + 2.2;

/// How one machine is moving now.
#[derive(Clone, Debug, PartialEq)]
pub struct Gait {
    ty: MachineType,
    /// how fast it works, eased: 0 stands still, 1 is full speed
    pub pace: f32,
    /// seconds of work at full speed so far: what spins, blinks and types goes by this
    pub worked: f32,
    /// work cycles finished so far
    pub cycles: u32,
    /// 0..1, the share of the current cycle
    pub cycle: f32,
    /// false while it waits for somebody to come and work here: the chair is empty
    pub staffed: bool,
    /// 0..1, the show after a delivery, eased
    pub delivery: f32,
    /// sim time (seconds)
    now: f32,
    /// makes two machines of a kind move out of step
    seed: f32,
    delivered: u64,
    delivered_at: f32,
    /// the cycle's share at the last two ticks: what is shown runs from one to the other
    last: (f32, f32),
    /// it stands under the Garage's roof
    indoors: bool,
    /// under another floor, where its hood takes the smoke away
    hooded: bool,
    puffs: Vec<Born>,
    /// puffs each vent owes (it lets one go when this passes 1)
    owed: [f32; 4],
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Born {
    vent: usize,
    at: f32,
    seed: f32,
}

/// How somebody on a belt gets along: they walk while it carries them, and stand when it holds them.
#[derive(Clone, Copy, Debug)]
struct Walk {
    /// 0 stands, 1 walks, eased
    pace: f32,
    /// cycles walked so far
    cycle: f32,
}

/// Cycles a second of somebody walking along a belt.
const HURRY: f32 = 1.05;

/// Everything's movement. Call `update` once a frame, then ask for poses.
#[derive(Default)]
pub struct Motion {
    machines: HashMap<u32, Gait>,
    walks: HashMap<u32, Walk>,
    /// sim time in seconds, with the part of the next tick already elapsed
    now: f32,
    tick: u64,
}

fn seed_of(id: u32) -> f32 {
    (id as f32 * 0.618_034).fract()
}

/// Moves `v` towards `to`, all the way in `seconds`.
fn approach(v: f32, to: f32, dt: f32, seconds: f32) -> f32 {
    let step = dt / seconds;
    if (to - v).abs() <= step { to } else { v + step * (to - v).signum() }
}

impl Motion {
    /// Bring every machine up to the sim's present, `alpha` of the way into the next tick.
    pub fn update(&mut self, sim: &mut Sim, alpha: f32) {
        let tick = sim.state().tick;
        let now = ((tick as f64 + alpha as f64) / TICKS_PER_SECOND as f64) as f32;
        // Another game was loaded, or this is the first look at it: nothing to ease from.
        if tick < self.tick || now - self.now > 5.0 {
            self.machines.clear();
            self.walks.clear();
        }
        let dt = (now - self.now).max(0.0);
        let ticked = tick != self.tick;
        self.now = now;
        self.tick = tick;
        let ids: Vec<(u32, MachineType)> = sim.state().entities.values().filter_map(|e| e.as_machine().map(|m| (m.id, m.ty))).collect();
        self.machines.retain(|id, _| sim.state().machine(*id).is_some());
        for (id, ty) in ids {
            let speed = pace_of(sim, id);
            let staffed = staffed(sim, id);
            let cycle = cycle_progress(sim.world(), id).map(|c| c as f32);
            let delivered = sim.state().machine(id).and_then(|m| m.flow.as_ref()).map_or(0, |f| f.inp.values().sum());
            let g = self.machines.entry(id).or_insert_with(|| Gait::found(ty, id, now, speed, cycle.unwrap_or(0.0), delivered));
            match cycle {
                Some(c) if ticked => g.last = (g.last.1, c),
                Some(_) => {}
                // Servers and sinks have no work cycle: what they show goes round by the clock.
                None => {
                    let c = (g.worked / CLOCK_CYCLE).fract();
                    g.last = (c, c);
                }
            }
            if delivered != g.delivered {
                g.delivered = delivered;
                g.delivered_at = now;
            }
            g.staffed = staffed;
            let at = sim.state().machine(id).map(|m| footprint_centre(m.x, m.y, size_of(ty.into()))).unwrap_or_default();
            g.indoors = room::indoors(at);
            g.hooded = room::under_a_floor(at);
            g.advance(now, dt, speed, alpha);
        }
        let people: HashMap<u32, bool> =
            scene::items(sim, alpha).iter().filter(|i| people::hired(i.kind).is_some()).map(|i| (i.id, i.moving)).collect();
        self.walks.retain(|id, _| people.contains_key(id));
        for (id, moving) in people {
            let w = self.walks.entry(id).or_insert(Walk { pace: moving as u32 as f32, cycle: seed_of(id) });
            w.pace = approach(w.pace, moving as u32 as f32, dt, 0.4);
            w.cycle += dt * HURRY * w.pace;
        }
    }

    pub fn gait(&self, id: u32) -> Option<&Gait> {
        self.machines.get(&id)
    }

    /// The pose of a machine's part.
    pub fn pose(&self, id: u32, moves: Move) -> Pose {
        self.machines.get(&id).map_or(Pose::REST, |g| g.pose(moves))
    }

    /// How somebody who works at a machine sits or stands now; nobody is there when the job has no staff.
    pub fn worker(&self, id: u32, who: usize) -> Option<Figure> {
        let g = self.machines.get(&id).filter(|g| g.staffed)?;
        let w = people::crew(g.ty).get(who)?;
        let busy = g.pace.clamp(0.0, 1.0);
        let t = g.now + (g.seed + w.seed) * 11.0;
        Some(match w.job {
            Job::Desk(seat) => people::sitting(seat, t, busy),
            Job::Board => people::writing(t, busy),
            Job::Stand(carry) => people::standing(t, carry),
        })
    }

    /// How somebody on a belt walks or waits now.
    pub fn rider(&self, item: u32, carry: Carry) -> Figure {
        let t = self.now + seed_of(item) * 40.0;
        let still = people::standing(t, carry);
        match self.walks.get(&item) {
            Some(w) if w.pace > 0.0 => still.blend(&people::walking(w.cycle, t, carry), smooth(w.pace)),
            _ => still,
        }
    }

    /// Seconds into the game, as everything that moves counts them.
    pub fn now(&self) -> f32 {
        self.now
    }

    /// How far along the belts of a tier have run, as a share of a cell (0..1): their surface repeats
    /// once a cell.
    pub fn belt_run(&self, tier: usize) -> f32 {
        let ticks = BELT_TIERS[tier.min(BELT_TIERS.len() - 1)].ticks_per_cell.unwrap_or(1) as f32;
        (self.now * TICKS_PER_SECOND as f32 / ticks).fract()
    }

    /// Smoke and steam in the air.
    pub fn puffs(&self, sim: &Sim) -> Vec<Puff> {
        let mut out = Vec::new();
        for (id, g) in &self.machines {
            if g.puffs.is_empty() {
                continue;
            }
            let Some(m) = sim.state().machine(*id) else { continue };
            let turn = Quat::from_rotation_y(yaw_of(m.dir));
            let centre = footprint_centre(m.x, m.y, size_of(m.ty.into()));
            out.extend(g.puffs.iter().filter(|b| !(g.hooded && vents(g.ty)[b.vent].fume == Fume::Smoke)).map(|b| puff(&vents(g.ty)[b.vent], b, g, centre, turn)));
        }
        out
    }
}

/// How fast a machine works now: 0 when something stops it, less than 1 when its network is short.
fn pace_of(sim: &mut Sim, id: u32) -> f32 {
    let Some(m) = sim.state().machine(id) else { return 0.0 };
    if m.stall.is_some() {
        return 0.0;
    }
    sim.machine_speed(id) as f32
}

/// Is somebody there? An agent's robot always is, even when it waits for a human to approve its work.
fn staffed(sim: &Sim, id: u32) -> bool {
    sim.state()
        .machine(id)
        .is_some_and(|m| m.stall != Some(StallReason::NoStaff) || matches!(m.ty, MachineType::Coder | MachineType::Reviewer | MachineType::Swarm))
}

/// Is the belt standing still under something that can't move on?
pub fn belt_held(e: &Entity) -> bool {
    let Entity::Belt(b) = e else { return false };
    b.item.is_some() && BELT_TIERS[b.tier].ticks_per_cell.is_some_and(|t| b.progress >= t)
}

/// Where the wind has carried a puff of smoke by the end of its life, in metres.
const WIND: Vec3 = Vec3::new(5.0, 0.0, 1.6);

fn puff(v: &Vent, b: &Born, g: &Gait, centre: Vec3, turn: Quat) -> Puff {
    let age = ((g.now - b.at) / v.life).clamp(0.0, 1.0);
    // It leaves fast and slows down; it drifts a little, each puff its own way.
    let gone = 1.0 - (1.0 - age) * (1.0 - age);
    let away = b.seed * TAU;
    let drift = Vec3::new(away.sin(), 0.0, away.cos()) * v.grow * 0.35 * age;
    let mut at = v.at;
    let mut wind = Vec3::ZERO;
    if v.fume == Fume::Smoke {
        wind = WIND * age * age;
        if g.indoors {
            at.y = FLUE_TOP;
        }
    }
    let pos = centre + turn * (at + v.out * gone + Vec3::Y * v.rise * gone) + drift + wind;
    let size = v.size + v.grow * gone;
    // it thins out as it spreads
    Puff { fume: v.fume, pos, size, thick: smooth(age * 8.0) * (1.0 - age), turn: away + age * (b.seed - 0.5) * 2.0 }
}

/// 0..1: is this the moment to glance up from the work?
fn glance(t: f32) -> f32 {
    bump(t.rem_euclid(GLANCE_EVERY), 0.0, GLANCE)
}

impl Gait {
    /// A machine seen for the first time: as if it had been doing this all along.
    fn found(ty: MachineType, id: u32, now: f32, pace: f32, cycle: f32, delivered: u64) -> Gait {
        let seed = seed_of(id);
        let mut g = Gait {
            ty,
            pace,
            worked: now * pace + seed * 10.0,
            cycles: id % 7,
            cycle,
            staffed: true,
            delivery: 0.0,
            now,
            seed,
            delivered,
            delivered_at: f32::MIN,
            last: (cycle, cycle),
            indoors: false,
            hooded: false,
            puffs: Vec::new(),
            owed: [0.0; 4],
        };
        // the smoke already in the air
        let life = vents(ty).iter().map(|v| v.life).fold(0.0, f32::max);
        let steps = (life * 20.0) as i32;
        for k in 0..steps {
            g.smoke(now - life + k as f32 / 20.0, 0.05);
        }
        g
    }

    fn advance(&mut self, now: f32, dt: f32, speed: f32, alpha: f32) {
        self.now = now;
        self.pace = approach(self.pace, speed, dt, SPIN_UP);
        self.worked += dt * self.pace;
        // From the last tick's progress to this one's; a smaller number means a new cycle began.
        let (a, b) = self.last;
        let to = if b < a { b + 1.0 } else { b };
        let shown = a + (to - a) * alpha.clamp(0.0, 1.0);
        let before = std::mem::replace(&mut self.cycle, shown.rem_euclid(1.0));
        if self.cycle < before - 1e-3 {
            self.cycles += 1;
        }
        let showing = now - self.delivered_at < DELIVERY;
        self.delivery = approach(self.delivery, if showing { 1.0 } else { 0.0 }, dt, 0.35);
        self.smoke(now, dt);
    }

    /// Let go new puffs, and forget those that are gone.
    fn smoke(&mut self, now: f32, dt: f32) {
        let vents = vents(self.ty);
        self.puffs.retain(|b| now - b.at < vents[b.vent].life);
        for (i, v) in vents.iter().enumerate() {
            let strength = if v.on_delivery { self.delivery } else { self.pace.min(1.0) };
            self.owed[i] += v.rate * strength * dt;
            // after a long frame one puff is enough
            if self.owed[i] >= 1.0 {
                self.owed[i] = self.owed[i].fract();
                let seed = ((now * 7.3).sin() * 43.7 + self.seed * 9.1 + i as f32 * 0.37).rem_euclid(1.0);
                self.puffs.push(Born { vent: i, at: now, seed });
            }
        }
    }

    pub fn pose(&self, moves: Move) -> Pose {
        let busy = self.pace.clamp(0.0, 1.0);
        let on = self.pace > 0.05;
        // a clock of their own for robots and animals: they move even when the work has stopped
        let life = |seed: f32| self.now + (self.seed + seed) * 11.0;
        match moves {
            Move::Spin { axis, hz } => Pose::turned(Quat::from_axis_angle(axis, (self.worked * hz).fract() * TAU)),
            Move::Swing { axis, angle, hz } => Pose::turned(Quat::from_axis_angle(axis, (self.worked * hz * TAU).sin() * angle * busy)),
            Move::Row { gap, hz } => Pose::shifted(gap * (self.worked * hz).fract()),
            Move::Stroke { by, cycles } => Pose::shifted(by * (0.5 - 0.5 * ((self.cycles as f32 + self.cycle) / cycles * TAU).cos())),
            Move::Toss { by } => {
                let up = ((self.cycle - 0.8) / 0.2).clamp(0.0, 1.0);
                Pose { turn: Quat::from_rotation_y(smooth(up) * TAU), ..Pose::shifted(by * 4.0 * up * (1.0 - up)) }
            }
            Move::Door { angle } => Pose::turned(Quat::from_rotation_y(angle * bump(self.cycle, 0.78, 1.0))),
            Move::Shutter => Pose { scale: Vec3::new(1.0, 1.0 - 0.8 * bump(self.cycle, 0.7, 1.0), 1.0), ..Pose::REST },
            Move::During { from, to } => Pose::shown(self.cycle >= from && self.cycle <= to),
            Move::Lit => Pose::shown(on),
            Move::Blink { hz, share, phase } => Pose::shown(on && (self.worked * hz + phase).fract() < share),
            Move::Flicker => {
                let t = self.worked * 9.0;
                let flare = 0.86 + 0.09 * t.sin() + 0.05 * (t * 2.7).sin();
                Pose { scale: Vec3::new(flare * busy.max(0.01), flare * busy.max(0.01), 1.0), shown: on, ..Pose::REST }
            }
            Move::Alight => {
                let flare = 1.0 + 0.1 * (self.now * 60.0).sin();
                Pose { scale: Vec3::new(flare, 1.0, flare), shown: self.delivery > 0.3, ..Pose::REST }
            }
            Move::Aside { axis, angle } => Pose::turned(Quat::from_axis_angle(axis, angle * smooth(self.delivery))),
            Move::Shake => {
                let t = self.now * 50.0;
                let shake = Vec3::new(t.sin(), 0.0, (t * 1.3).cos()) * 0.012 + Vec3::Y * (0.09 + 0.02 * (t * 0.7).sin());
                Pose::shifted(shake * smooth(self.delivery))
            }
            Move::Body { seed } => {
                let t = life(seed);
                // + leans back
                let back = 0.16 * (1.0 - busy) - 0.04 * busy;
                let turn = Quat::from_rotation_x(back + 0.012 * (t * 1.6).sin()) * Quat::from_rotation_z(0.015 * (t * 0.7).sin());
                Pose::turned(turn)
            }
            Move::Head { seed } => {
                let t = life(seed);
                // Eyes on the screen, reading from side to side; now and then a look up.
                let reading = Quat::from_rotation_y(0.15 * (t * 1.9).sin()) * Quat::from_rotation_x(-0.2 + 0.05 * (t * 0.8).sin());
                let working = reading.slerp(look_around(t), glance(t));
                Pose::turned(look_around(t).slerp(working, busy))
            }
            Move::Hand { seed } => {
                let t = life(seed);
                // Fast taps in bursts, with a pause to think.
                let burst = smooth((t * 0.9).sin() * 2.0 + 1.4);
                let tap = (t * 31.0 + seed * TAU).sin().max(0.0);
                let reach = Quat::from_rotation_y(0.05 * (t * 3.1).sin() * burst * busy);
                Pose::turned(reach * Quat::from_rotation_x(0.02 + 0.15 * tap * burst * busy))
            }
            Move::Scurry { seed } => {
                // Round and round a small circle; `worked` hurries it on.
                let a = (self.now * 0.5 + self.worked * 0.9 + seed * 2.0).rem_euclid(TAU);
                let r = 0.3;
                // it faces -Z at rest, and runs along the circle
                let at = Vec3::new(a.cos() - 1.0, 0.0, a.sin()) * r;
                Pose { turn: Quat::from_rotation_y(PI - a), ..Pose::shifted(at) }
            }
        }
    }
}
