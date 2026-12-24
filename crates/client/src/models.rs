//! How things look. Buildings, belts, items and power and compute lines are models made in Blender
//! (the "clean industrial" look, Ivan's pick 2026-12-21; the scripts are in `crates/game3d/models`),
//! named here by their glTF file. A building's status lamp is a pair of simple shapes so its colour
//! can follow the machine's mood; buildings without a model would fall back to shapes. Pure data, so
//! it is tested without an engine; the Bevy adapter loads the files and turns parts into meshes.
//!
//! A model is in local space: metres, the footprint's centre on the ground at the origin, the
//! front (the building's output side, `dir`) towards -Z.

use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::OnceLock;

use autonation_sim::inspect::BeltFeeds;
use autonation_sim::types::{Item, Mark, Verdict};
use autonation_sim::{EntityType, ItemKind, LineType, MachineType};
use glam::{Quat, Vec3};

use crate::place::LEVEL_HEIGHT;

/// Metres per grid cell. Buildings grow with it; people, desks and belts keep their real size
/// (Ivan, 2026-12-21: buildings must dwarf a person, as in Satisfactory).
pub const CELL: f32 = 4.0;

/// Buildings are drawn in design units where a cell is 2 units wide; `p` grows them by this.
const GROW: f32 = CELL / 2.0;

/// Design units to metres, for placing a real-size thing inside a building.
fn at(v: [f32; 3]) -> [f32; 3] {
    [v[0] * GROW, v[1] * GROW, v[2] * GROW]
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Shape {
    Cube,
    Sphere,
    Cylinder,
    Cone,
    Capsule,
    Torus,
}

/// Marker colours of the sketchbook palette.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Ink {
    Paper,
    Cardboard,
    Wood,
    Blue,
    Yellow,
    Red,
    Green,
    Grey,
    Dark,
    Skin,
    Screen,
    Purple,
    Orange,
    Brown,
}

impl Ink {
    pub const ALL: [Ink; 14] = [
        Ink::Paper,
        Ink::Cardboard,
        Ink::Wood,
        Ink::Blue,
        Ink::Yellow,
        Ink::Red,
        Ink::Green,
        Ink::Grey,
        Ink::Dark,
        Ink::Skin,
        Ink::Screen,
        Ink::Purple,
        Ink::Orange,
        Ink::Brown,
    ];

    /// sRGB, 0..1.
    pub fn rgb(self) -> [f32; 3] {
        match self {
            Ink::Paper => [0.97, 0.95, 0.90],
            Ink::Cardboard => [0.80, 0.69, 0.52],
            Ink::Wood => [0.66, 0.50, 0.34],
            Ink::Blue => [0.38, 0.56, 0.85],
            Ink::Yellow => [0.96, 0.79, 0.30],
            Ink::Red => [0.89, 0.42, 0.33],
            Ink::Green => [0.45, 0.74, 0.43],
            Ink::Grey => [0.62, 0.64, 0.67],
            Ink::Dark => [0.30, 0.30, 0.34],
            Ink::Skin => [0.98, 0.86, 0.72],
            Ink::Screen => [0.55, 0.85, 0.80],
            Ink::Purple => [0.66, 0.55, 0.85],
            Ink::Orange => [0.95, 0.60, 0.30],
            Ink::Brown => [0.45, 0.32, 0.22],
        }
    }
}

/// One shape of a model.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Part {
    pub shape: Shape,
    pub ink: Ink,
    pub pos: Vec3,
    pub scale: Vec3,
    pub rot: Quat,
    /// ink outline thickness, as a share of the part's size (0 = none)
    pub outline: f32,
    /// the face of the building: changes colour with how the machine is doing
    pub mood: bool,
}

const O: f32 = 0.06;

/// A building part, in design units (grown to the cell size).
fn p(shape: Shape, ink: Ink, pos: [f32; 3], scale: [f32; 3]) -> Part {
    let mut part = h(shape, ink, pos, scale);
    part.pos *= GROW;
    part.scale *= GROW;
    part
}

/// A real-size part (people, desks, belts, cables), in metres.
fn h(shape: Shape, ink: Ink, pos: [f32; 3], scale: [f32; 3]) -> Part {
    Part { shape, ink, pos: Vec3::from(pos), scale: Vec3::from(scale), rot: Quat::IDENTITY, outline: O, mood: false }
}

impl Part {
    fn rot(mut self, q: Quat) -> Part {
        self.rot = q;
        self
    }
    fn plain(mut self) -> Part {
        self.outline = 0.0;
        self
    }
    fn mood(mut self) -> Part {
        self.mood = true;
        self
    }
}

/// A model file made in Blender, in `crates/game3d/assets/models/`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Model {
    /// path under the assets folder
    pub file: &'static str,
    /// top of the model in metres (the exporter prints it; a test checks the file)
    pub height: f32,
    /// where the status lamp sits, in the model's space (metres, front towards -Z)
    pub lamp: [f32; 3],
}

pub(crate) const fn model(file: &'static str, height: f32, lamp: [f32; 3]) -> Model {
    Model { file, height, lamp }
}

const DESK_LAMP: [f32; 3] = [1.8, 1.45, -0.9];
/// On the window sill of a pod or a one-cell room.
const SILL_LAMP: [f32; 3] = [-1.13, 1.16, -1.84];
/// On top of the hatch in the front of a two-cell room.
pub(crate) const HATCH_LAMP: [f32; 3] = [-2.05, 1.56, -3.55];
const JUNCTION_LAMP: [f32; 3] = [1.55, 2.62, -1.55];
const LIFT_LAMP: [f32; 3] = [1.6, 1.25, -1.55];
const BRIDGE_LAMP: [f32; 3] = [1.2, 3.06, -1.6];
const CABINET_LAMP: [f32; 3] = [0.75, 2.28, -0.75];

/// The Blender model of a building type, if it has one yet.
pub fn machine_model(t: MachineType) -> Option<Model> {
    use MachineType as M;
    Some(match t {
        M::Generator => model("models/generator.gltf", 10.02, [-1.6, 1.4, -3.3]),
        M::Assembler => model("models/assembler.gltf", 7.72, [0.0, 5.45, -4.25]),
        M::Server => model("models/server.gltf", 4.98, [-2.9, 1.4, -3.55]),
        M::Office => model("models/office.gltf", 1.34, DESK_LAMP),
        M::CopilotDesk => model("models/copilot_desk.gltf", 1.34, DESK_LAMP),
        M::SeniorDesk => model("models/senior_desk.gltf", 3.38, SILL_LAMP),
        M::LabelDesk => model("models/label_desk.gltf", 1.34, DESK_LAMP),
        M::Coder => model("models/coder.gltf", 4.05, SILL_LAMP),
        M::Reviewer => model("models/reviewer.gltf", 4.31, SILL_LAMP),
        M::CoalMine => model("models/coal_mine.gltf", 9.38, [-2.05, 1.55, -2.05]),
        M::DataMine => model("models/data_mine.gltf", 9.20, [0.45, 2.2, -3.3]),
        M::ShipIt => model("models/ship_it.gltf", 6.62, [-0.45, 0.9, -3.6]),
        M::Trash => model("models/trash.gltf", 1.97, [1.3, 1.0, -1.3]),
        M::University => model("models/university.gltf", 5.10, [-3.05, 1.52, -3.3]),
        M::ProductOwner => model("models/product_owner.gltf", 5.49, HATCH_LAMP),
        M::BugBash => model("models/bug_bash.gltf", 5.49, HATCH_LAMP),
        M::Hackathon => model("models/hackathon.gltf", 5.49, HATCH_LAMP),
        M::CoffeeMachine => model("models/coffee_machine.gltf", 4.85, [2.2, 1.41, 0.8]),
        M::Splitter => model("models/splitter.gltf", 2.90, JUNCTION_LAMP),
        M::Merger => model("models/merger.gltf", 3.11, JUNCTION_LAMP),
        M::FilterSplitter => model("models/filter_splitter.gltf", 2.82, JUNCTION_LAMP),
        M::OverflowSplitter => model("models/overflow_splitter.gltf", 3.20, JUNCTION_LAMP),
        M::Manager => model("models/manager.gltf", 6.19, [-1.3, 0.9, -3.72]),
        M::Swarm => model("models/swarm.gltf", 5.82, [-1.3, 0.9, -3.72]),
        M::Finisher => model("models/finisher.gltf", 4.75, [-1.3, 0.9, -3.72]),
        M::ComplianceDesk => model("models/compliance.gltf", 6.15, [-1.3, 0.9, -3.72]),
        M::Simplifier => model("models/simplifier.gltf", 5.10, [-1.3, 0.9, -3.72]),
        M::TurbineHall => model("models/turbine_hall.gltf", 10.02, [-2.0, 0.9, -5.72]),
        M::GpuHall => model("models/gpu_hall.gltf", 7.37, [-1.5, 0.9, -5.72]),
        M::AiLab => model("models/ai_lab.gltf", 5.81, [-1.45, 0.9, -3.72]),
        M::IntegrationDesk => model("models/integration_desk.gltf", 6.07, [-2.6, 0.9, -3.72]),
        M::AppStudio => model("models/app_studio.gltf", 7.38, [-2.0, 0.9, -5.72]),
        M::EvalBench => model("models/eval_bench.gltf", 5.70, [-1.3, 0.9, -3.72]),
        M::PlatformTeam => model("models/platform_team.gltf", 9.43, [-2.0, 0.9, -5.72]),
        M::FineTuningRig => model("models/fine_tuning_rig.gltf", 8.43, [-2.0, 0.9, -5.72]),
        M::Boardroom => model("models/boardroom.gltf", 8.72, [-2.0, 0.9, -5.72]),
        M::Summarizer => model("models/summarizer.gltf", 5.75, [-1.3, 0.9, -3.72]),
        M::BeltLift => model("models/belt_lift.gltf", 5.46, LIFT_LAMP),
        M::BeltLiftExit => model("models/belt_lift_exit.gltf", 5.46, LIFT_LAMP),
        M::BeltBridge => model("models/belt_bridge.gltf", 3.79, BRIDGE_LAMP),
        M::BeltBridgeExit => model("models/belt_bridge_exit.gltf", 3.79, BRIDGE_LAMP),
        M::PowerRiser => model("models/power_riser.gltf", 4.99, CABINET_LAMP),
        M::ComputeRiser => model("models/compute_riser.gltf", 4.99, CABINET_LAMP),
        M::PowerTrunk => model("models/power_trunk.gltf", 4.04, CABINET_LAMP),
        M::ComputeTrunk => model("models/compute_trunk.gltf", 4.04, CABINET_LAMP),
        // the back rooms: desk-sized, in cells of a metre
        M::InTray => model("models/in_tray.gltf", 1.25, [-0.32, 0.75, -0.28]),
        M::CardWall => model("models/card_wall.gltf", 1.65, [-0.38, 0.6, 0.1]),
        M::OutTray => model("models/out_tray.gltf", 1.11, [0.36, 0.88, 0.24]),
        M::PowerStrip => model("models/power_strip.gltf", 0.32, [0.1, 0.1, -0.34]),
        M::Router => model("models/router.gltf", 0.77, [-0.24, 0.34, -0.26]),
        M::MatchingDesk => model("models/matching_desk.gltf", 1.13, [-0.36, 0.64, 0.36]),
        M::ScreeningBot => model("models/screening_bot.gltf", 1.17, [-0.3, 0.56, 0.3]),
        M::ReferencePhone => model("models/reference_phone.gltf", 0.94, [-0.35, 0.57, 0.35]),
        M::Shredder => model("models/shredder.gltf", 0.80, [-0.28, 0.59, 0.28]),
        M::SortingTray => model("models/sorting_tray.gltf", 0.33, [-0.32, 0.28, 0.32]),
        M::JoiningTray => model("models/joining_tray.gltf", 0.38, [-0.32, 0.28, 0.32]),
    })
}

/// How a belt cell looks, by where things come onto it: it bends when they only come from one side, and it is
/// open at the side where others run into it. Left and right are those of somebody riding it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum BeltShape {
    Straight,
    BendLeft,
    BendRight,
    JoinLeft,
    JoinRight,
    JoinBoth,
}

impl BeltShape {
    pub fn of(f: BeltFeeds) -> BeltShape {
        match (f.behind, f.left, f.right) {
            (_, false, false) => BeltShape::Straight,
            (false, true, false) => BeltShape::BendLeft,
            (false, false, true) => BeltShape::BendRight,
            (true, true, false) => BeltShape::JoinLeft,
            (true, false, true) => BeltShape::JoinRight,
            (_, true, true) => BeltShape::JoinBoth,
        }
    }
}

/// By tier and `BeltShape`.
const BELT_FILES: [[&str; 6]; 3] = [
    ["models/belt_0.gltf", "models/belt_0_left.gltf", "models/belt_0_right.gltf", "models/belt_0_from_left.gltf", "models/belt_0_from_right.gltf", "models/belt_0_from_both.gltf"],
    ["models/belt_1.gltf", "models/belt_1_left.gltf", "models/belt_1_right.gltf", "models/belt_1_from_left.gltf", "models/belt_1_from_right.gltf", "models/belt_1_from_both.gltf"],
    ["models/belt_2.gltf", "models/belt_2_left.gltf", "models/belt_2_right.gltf", "models/belt_2_from_left.gltf", "models/belt_2_from_right.gltf", "models/belt_2_from_both.gltf"],
];

/// The Blender model of a belt cell of `tier`.
pub fn belt_model(tier: usize, shape: BeltShape) -> Model {
    model(BELT_FILES[tier.min(2)][shape as usize], 0.26, [0.0; 3])
}

/// Every model file, for loading them up front.
pub fn model_files() -> Vec<&'static str> {
    let mut files: Vec<&'static str> = MachineType::ALL.iter().filter_map(|&t| machine_model(t)).map(|m| m.file).collect();
    files.extend(BELT_FILES.iter().flatten());
    files.extend(ITEM_MODELS.iter().map(|&(k, look)| item_model(k, look).file));
    files.extend(LINE_FILES.iter().flatten().flat_map(|&(hub, run)| [hub, run]));
    files.extend(crate::people::FILES);
    files.extend(FITTINGS);
    files.push(crate::gear::SCOOTER);
    files.extend(crate::lobby::board().map(|b| b.file));
    files.extend(crate::room::model_files());
    files.extend(crate::row::model_files());
    files.extend(crate::shop::meters().into_iter().map(|(_, at)| at.file));
    files
}

/// The shapes drawn on top of a Blender model: a status lamp on a short post, green while the
/// machine works (its colour follows the machine's mood).
fn lamp_parts(m: Model, small: bool) -> Vec<Part> {
    let [x, y, z] = m.lamp;
    let k = if small { 0.35 } else { 1.0 };
    vec![
        h(Shape::Cylinder, Ink::Dark, [x, y + 0.08 * k, z], [0.06 * k, 0.16 * k, 0.06 * k]).plain(),
        h(Shape::Sphere, Ink::Green, [x, y + 0.24 * k, z], [0.22 * k; 3]).plain().mood(),
    ]
}

/// Footprint side in design units.
fn side(t: MachineType) -> f32 {
    autonation_sim::config::building(t).size as f32 * 2.0
}

/// A real-size person standing or sitting at `at` (feet, metres), facing -Z, in a shirt of `shirt`.
fn person(out: &mut Vec<Part>, at: [f32; 3], shirt: Ink) {
    let [x, y, z] = at;
    out.push(h(Shape::Capsule, shirt, [x, y + 0.75, z], [0.55, 0.45, 0.5]));
    out.push(h(Shape::Sphere, Ink::Skin, [x, y + 1.45, z], [0.5, 0.55, 0.5]).mood());
    out.push(h(Shape::Sphere, Ink::Dark, [x - 0.1, y + 1.5, z - 0.23], [0.08, 0.1, 0.06]).plain());
    out.push(h(Shape::Sphere, Ink::Dark, [x + 0.1, y + 1.5, z - 0.23], [0.08, 0.1, 0.06]).plain());
}

/// An AI agent: a robot with an antenna.
fn robot(out: &mut Vec<Part>, at: [f32; 3], body: Ink) {
    let [x, y, z] = at;
    out.push(h(Shape::Capsule, body, [x, y + 0.7, z], [0.6, 0.45, 0.6]));
    out.push(h(Shape::Cube, Ink::Grey, [x, y + 1.45, z], [0.6, 0.5, 0.55]).mood());
    out.push(h(Shape::Cube, Ink::Screen, [x, y + 1.47, z - 0.28], [0.45, 0.22, 0.02]).plain());
    out.push(h(Shape::Cylinder, Ink::Dark, [x, y + 1.85, z], [0.04, 0.3, 0.04]).plain());
    out.push(h(Shape::Sphere, Ink::Red, [x, y + 2.02, z], [0.14, 0.14, 0.14]).plain());
}

/// A desk across the front of a 1-cell job, with a monitor facing the worker.
fn desk(out: &mut Vec<Part>, top: Ink) {
    out.push(h(Shape::Cube, Ink::Grey, [0.0, 0.03, 0.0], [CELL * 0.9, 0.06, CELL * 0.9]).plain());
    out.push(h(Shape::Cube, top, [0.0, 0.4, -0.45], [1.6, 0.8, 0.7]));
    out.push(h(Shape::Cube, Ink::Dark, [0.0, 1.05, -0.62], [0.8, 0.5, 0.06]));
    out.push(h(Shape::Cube, Ink::Screen, [0.0, 1.05, -0.58], [0.7, 0.4, 0.02]).plain());
}

/// A low platform under a 2- or 3-cell building.
fn base(out: &mut Vec<Part>, s: f32, ink: Ink) {
    out.push(p(Shape::Cube, ink, [0.0, 0.1, 0.0], [s * 0.92, 0.2, s * 0.92]));
}

/// A sign on the front of a building, in its colour.
fn sign(out: &mut Vec<Part>, s: f32, y: f32, ink: Ink) {
    out.push(p(Shape::Cube, ink, [0.0, y, -s * 0.47], [s * 0.6, 0.35, 0.05]).plain());
}

/// The shapes of a building type: its whole model, or only the status lamp when it has a
/// Blender model (`machine_model`).
pub fn machine_parts(t: MachineType) -> Vec<Part> {
    if let Some(m) = machine_model(t) {
        return lamp_parts(m, autonation_sim::config::building(t).small);
    }
    use MachineType as M;
    let s = side(t);
    let mut o = Vec::new();
    match t {
        M::CoalMine => {
            base(&mut o, s, Ink::Grey);
            o.push(p(Shape::Cone, Ink::Dark, [0.4, 0.9, 0.4], [2.4, 1.6, 2.4]));
            o.push(p(Shape::Cube, Ink::Wood, [-1.0, 1.2, -0.6], [0.2, 2.2, 0.2]));
            o.push(p(Shape::Cube, Ink::Wood, [0.0, 2.3, -0.6], [2.2, 0.2, 0.2]));
            o.push(p(Shape::Cylinder, Ink::Grey, [0.6, 2.0, -0.6], [0.5, 0.15, 0.5]).rot(Quat::from_rotation_x(FRAC_PI_2)));
            o.push(p(Shape::Cube, Ink::Brown, [-1.0, 0.4, -1.4], [1.0, 0.5, 0.8]));
        }
        M::Generator => {
            base(&mut o, s, Ink::Grey);
            o.push(p(Shape::Cube, Ink::Red, [0.0, 1.1, 0.2], [2.8, 1.8, 2.4]).mood());
            o.push(p(Shape::Cylinder, Ink::Dark, [0.9, 2.8, 0.8], [0.6, 2.2, 0.6]));
            o.push(p(Shape::Cylinder, Ink::Grey, [-0.6, 2.2, 0.6], [0.9, 0.3, 0.9]));
            o.push(p(Shape::Cube, Ink::Yellow, [0.0, 1.3, -1.02], [1.0, 0.6, 0.05]).plain());
        }
        M::DataMine => {
            base(&mut o, s, Ink::Grey);
            o.push(p(Shape::Cube, Ink::Blue, [0.0, 1.4, 0.4], [2.6, 2.4, 2.2]).mood());
            o.push(p(Shape::Cube, Ink::Paper, [0.0, 1.7, -0.72], [1.8, 0.25, 0.05]).plain());
            o.push(p(Shape::Cube, Ink::Paper, [0.0, 1.2, -0.72], [1.8, 0.25, 0.05]).plain());
            o.push(p(Shape::Cylinder, Ink::Dark, [0.7, 3.1, 0.6], [0.12, 0.9, 0.12]).plain());
            o.push(p(Shape::Sphere, Ink::Yellow, [0.7, 3.6, 0.6], [0.45, 0.45, 0.45]));
        }
        M::Server => {
            base(&mut o, s, Ink::Grey);
            for (i, x) in [-0.8f32, 0.8].into_iter().enumerate() {
                o.push(p(Shape::Cube, Ink::Dark, [x, 1.6, 0.2], [1.2, 3.0, 2.6]));
                for k in 0..5 {
                    let ink = if (k + i) % 2 == 0 { Ink::Screen } else { Ink::Green };
                    o.push(p(Shape::Cube, ink, [x, 0.6 + k as f32 * 0.5, -1.12], [0.9, 0.12, 0.03]).plain());
                }
            }
            o.push(p(Shape::Sphere, Ink::Blue, [0.0, 3.3, 0.2], [0.5, 0.5, 0.5]).mood());
        }
        M::Coder => {
            desk(&mut o, Ink::Cardboard);
            robot(&mut o, [0.0, 0.0, 0.35], Ink::Yellow);
        }
        M::Reviewer => {
            desk(&mut o, Ink::Cardboard);
            robot(&mut o, [0.0, 0.0, 0.35], Ink::Blue);
            o.push(h(Shape::Torus, Ink::Dark, [0.55, 1.3, 0.0], [0.45, 0.45, 0.45]).rot(Quat::from_rotation_x(FRAC_PI_2)).plain());
        }
        M::Assembler => {
            base(&mut o, s, Ink::Grey);
            o.push(p(Shape::Cube, Ink::Yellow, [0.0, 1.4, 0.0], [4.6, 2.6, 4.6]).mood());
            o.push(p(Shape::Torus, Ink::Dark, [0.0, 3.0, 0.0], [1.6, 1.6, 1.6]));
            o.push(p(Shape::Cylinder, Ink::Grey, [0.0, 3.0, 0.0], [0.8, 0.5, 0.8]));
            sign(&mut o, 4.6, 1.8, Ink::Paper);
        }
        M::ShipIt => {
            o.push(p(Shape::Cylinder, Ink::Grey, [0.0, 0.15, 0.0], [3.6, 0.3, 3.6]));
            o.push(p(Shape::Cylinder, Ink::Paper, [0.0, 1.6, 0.0], [1.2, 2.4, 1.2]).mood());
            o.push(p(Shape::Cone, Ink::Red, [0.0, 3.3, 0.0], [1.2, 1.0, 1.2]));
            o.push(p(Shape::Cylinder, Ink::Blue, [0.0, 2.1, -0.58], [0.45, 0.05, 0.45]).rot(Quat::from_rotation_x(FRAC_PI_2)).plain());
            for i in 0..3 {
                let a = i as f32 * TAU / 3.0;
                o.push(
                    p(Shape::Cube, Ink::Red, [a.sin() * 0.7, 0.85, a.cos() * 0.7], [0.1, 0.9, 0.7])
                        .rot(Quat::from_rotation_y(a)),
                );
            }
        }
        M::Trash => {
            o.push(p(Shape::Cylinder, Ink::Grey, [0.0, 0.6, 0.0], [1.3, 1.2, 1.3]).mood());
            o.push(p(Shape::Cylinder, Ink::Dark, [0.0, 1.25, 0.0], [1.45, 0.12, 1.45]));
            o.push(p(Shape::Cube, Ink::Dark, [0.0, 1.38, 0.0], [0.4, 0.12, 0.12]).plain());
        }
        M::University => {
            base(&mut o, s, Ink::Grey);
            o.push(p(Shape::Cube, Ink::Paper, [0.0, 1.2, 0.3], [3.2, 2.0, 2.4]).mood());
            o.push(p(Shape::Cone, Ink::Red, [0.0, 2.8, 0.3], [3.6, 1.2, 2.8]));
            for x in [-1.1f32, -0.37, 0.37, 1.1] {
                o.push(p(Shape::Cylinder, Ink::Paper, [x, 1.2, -1.15], [0.25, 2.0, 0.25]));
            }
            // a mortarboard on top
            o.push(p(Shape::Cube, Ink::Dark, [0.0, 3.55, 0.3], [0.9, 0.08, 0.9]));
        }
        M::ProductOwner => {
            base(&mut o, s, Ink::Grey);
            o.push(p(Shape::Cube, Ink::Cardboard, [0.0, 1.2, 1.2], [3.0, 2.0, 0.2]));
            for (i, x) in [-1.0f32, -0.3, 0.4, 1.0].into_iter().enumerate() {
                let ink = [Ink::Yellow, Ink::Paper, Ink::Green, Ink::Yellow][i];
                o.push(p(Shape::Cube, ink, [x, 1.4 + (i % 2) as f32 * 0.4, 1.08], [0.45, 0.4, 0.03]).plain());
            }
            person(&mut o, at([0.0, 0.2, 0.2]), Ink::Purple);
            o.push(h(Shape::Cube, Ink::Wood, [0.0, 0.8, -0.8 * GROW], [1.8, 0.8, 0.8]));
        }
        M::Office | M::CopilotDesk | M::SeniorDesk | M::LabelDesk => {
            let top = match t {
                M::CopilotDesk => Ink::Blue,
                M::SeniorDesk => Ink::Purple,
                M::LabelDesk => Ink::Paper,
                _ => Ink::Wood,
            };
            desk(&mut o, top);
            let shirt = match t {
                M::SeniorDesk => Ink::Purple,
                M::LabelDesk => Ink::Orange,
                _ => Ink::Green,
            };
            person(&mut o, [0.0, 0.0, 0.35], shirt);
            match t {
                M::CopilotDesk => {
                    // a small robot helper on the desk
                    o.push(h(Shape::Cube, Ink::Grey, [0.55, 0.95, -0.35], [0.3, 0.3, 0.3]));
                    o.push(h(Shape::Cube, Ink::Screen, [0.55, 0.97, -0.51], [0.22, 0.1, 0.02]).plain());
                }
                M::SeniorDesk => {
                    o.push(h(Shape::Torus, Ink::Dark, [0.0, 1.5, 0.11], [0.35, 0.35, 0.35]).rot(Quat::from_rotation_x(FRAC_PI_2)).plain());
                }
                M::LabelDesk => {
                    for k in 0..3 {
                        o.push(h(Shape::Cube, Ink::Paper, [-0.55, 0.85 + k as f32 * 0.06, -0.35], [0.4, 0.05, 0.3]).plain());
                    }
                }
                _ => {}
            }
        }
        M::BugBash => {
            base(&mut o, s, Ink::Grey);
            o.push(p(Shape::Cube, Ink::Green, [0.0, 1.0, 0.4], [3.2, 1.6, 2.2]).mood());
            for (x, z) in [(-0.9f32, -0.2f32), (0.2, 0.0), (1.0, 0.8), (-0.3, 0.9)] {
                o.push(p(Shape::Sphere, Ink::Red, [x, 2.0, z], [0.45, 0.3, 0.6]));
            }
            person(&mut o, at([-0.8, 0.2, -1.0]), Ink::Blue);
            person(&mut o, at([0.8, 0.2, -1.0]), Ink::Orange);
        }
        M::Hackathon => {
            base(&mut o, s, Ink::Grey);
            o.push(p(Shape::Cube, Ink::Orange, [0.0, 1.0, 0.6], [3.2, 1.6, 1.8]).mood());
            o.push(p(Shape::Cylinder, Ink::Yellow, [0.0, 1.85, 0.6], [1.2, 0.1, 1.2]));
            o.push(p(Shape::Cylinder, Ink::Red, [0.0, 1.92, 0.6], [1.0, 0.04, 1.0]).plain());
            person(&mut o, at([-0.8, 0.2, -0.9]), Ink::Purple);
            person(&mut o, at([0.8, 0.2, -0.9]), Ink::Green);
        }
        M::CoffeeMachine => {
            base(&mut o, s, Ink::Grey);
            o.push(p(Shape::Cube, Ink::Dark, [0.0, 1.3, 0.4], [2.0, 2.2, 1.6]).mood());
            o.push(p(Shape::Cube, Ink::Grey, [0.0, 1.0, -0.45], [1.0, 0.8, 0.2]));
            o.push(p(Shape::Cylinder, Ink::Paper, [0.0, 0.85, -0.55], [0.35, 0.4, 0.35]));
            o.push(p(Shape::Cylinder, Ink::Brown, [0.0, 1.06, -0.55], [0.3, 0.02, 0.3]).plain());
            o.push(p(Shape::Sphere, Ink::Red, [0.6, 2.0, -0.42], [0.2, 0.2, 0.2]).plain());
        }
        M::AiLab => {
            base(&mut o, s, Ink::Grey);
            o.push(p(Shape::Cube, Ink::Paper, [0.0, 1.3, 0.0], [3.4, 2.2, 3.4]).mood());
            sign(&mut o, s, 2.0, Ink::Purple);
        }
        M::IntegrationDesk
        | M::AppStudio
        | M::EvalBench
        | M::PlatformTeam
        | M::FineTuningRig
        | M::Boardroom
        | M::Manager
        | M::Swarm
        | M::TurbineHall
        | M::GpuHall
        | M::Finisher
        | M::ComplianceDesk
        | M::Simplifier
        | M::Summarizer => {
            let (height, ink) = match t {
                M::IntegrationDesk => (2.4, Ink::Yellow),
                M::AppStudio => (3.0, Ink::Blue),
                M::EvalBench => (2.0, Ink::Paper),
                M::FineTuningRig => (3.4, Ink::Purple),
                M::Boardroom => (3.2, Ink::Brown),
                M::Summarizer => (2.4, Ink::Blue),
                M::Manager => (2.6, Ink::Green),
                M::Finisher => (2.4, Ink::Yellow),
                M::ComplianceDesk => (2.6, Ink::Paper),
                M::Simplifier => (2.4, Ink::Green),
                M::TurbineHall => (4.0, Ink::Red),
                M::GpuHall => (3.4, Ink::Paper),
                _ => (3.6, Ink::Dark),
            };
            base(&mut o, s, Ink::Grey);
            let wide = s - 0.6;
            o.push(p(Shape::Cube, ink, [0.0, 0.2 + height / 2.0, 0.0], [wide, height, wide]).mood());
            sign(&mut o, s, height, Ink::Paper);
        }
        M::Splitter | M::Merger | M::FilterSplitter | M::OverflowSplitter => {
            let ink = match t {
                M::Splitter => Ink::Blue,
                M::Merger => Ink::Yellow,
                M::OverflowSplitter => Ink::Red,
                _ => Ink::Paper,
            };
            for (x, z) in [(-1.5, -1.5), (1.5, -1.5), (-1.5, 1.5), (1.5, 1.5)] {
                o.push(h(Shape::Cube, ink, [x, 1.2, z], [0.84, 2.4, 0.84]));
            }
            o.push(h(Shape::Cube, ink, [0.0, 2.5, 0.0], [3.9, 0.3, 3.9]).mood());
        }
        M::BeltLift | M::BeltLiftExit | M::BeltBridge | M::BeltBridgeExit | M::PowerRiser | M::ComputeRiser | M::PowerTrunk | M::ComputeTrunk => {
            let ink = if matches!(t, M::PowerRiser | M::PowerTrunk) { Ink::Yellow } else { Ink::Blue };
            o.push(h(Shape::Cube, ink, [0.0, 1.5, 0.0], [2.4, 3.0, 2.4]).mood());
        }
        // these all have a model
        M::InTray
        | M::CardWall
        | M::OutTray
        | M::PowerStrip
        | M::Router
        | M::MatchingDesk
        | M::ScreeningBot
        | M::ReferencePhone
        | M::Shredder
        | M::SortingTray
        | M::JoiningTray => {}
    }
    o
}

/// A belt cell: a dark track with side rails and chevrons, one more per tier.
pub fn belt_parts(tier: usize) -> Vec<Part> {
    let len = CELL * 0.95;
    let mut o = vec![
        h(Shape::Cube, Ink::Dark, [0.0, 0.12, 0.0], [1.9, 0.24, len]),
        h(Shape::Cube, Ink::Grey, [-0.85, 0.3, 0.0], [0.18, 0.18, len]).plain(),
        h(Shape::Cube, Ink::Grey, [0.85, 0.3, 0.0], [0.18, 0.18, len]).plain(),
    ];
    let ink = [Ink::Yellow, Ink::Orange, Ink::Red][tier.min(2)];
    for k in 0..=tier.min(2) {
        o.push(
            h(Shape::Cone, ink, [0.0, 0.26, (-0.2 + k as f32 * 0.45) * GROW], [0.7, 0.6, 0.05])
                .rot(Quat::from_rotation_x(-FRAC_PI_2))
                .plain(),
        );
    }
    o
}

/// Where a line runs inside its cell, so power and compute in one cell don't overlap.
pub fn line_offset(kind: LineType) -> f32 {
    match kind {
        LineType::PowerLine => -0.45 * GROW,
        LineType::ComputeLine => 0.45 * GROW,
    }
}

/// What a generator needs over its chimneys: pipes on through the roof, or a hood under another floor.
const FLUE: &str = "models/generator_flue.gltf";
const HOOD: &str = "models/generator_hood.gltf";
/// What joins the two ends of a link: up through a floor, across to the annex, or into a wall.
const LIFT_SHAFT: &str = "models/link_lift_shaft.gltf";
const BRIDGE_TUBE: &str = "models/link_bridge_tube.gltf";
const POWER: [&str; 3] = ["models/link_power_shaft.gltf", "models/link_power_tube.gltf", "models/link_power_stub.gltf"];
const COMPUTE: [&str; 3] = ["models/link_compute_shaft.gltf", "models/link_compute_tube.gltf", "models/link_compute_stub.gltf"];
const FITTINGS: [&str; 10] =
    [FLUE, HOOD, LIFT_SHAFT, BRIDGE_TUBE, POWER[0], POWER[1], POWER[2], COMPUTE[0], COMPUTE[1], COMPUTE[2]];

/// What a building needs besides its own model where it stands. `centre` is the middle of its footprint and
/// `yaw` the way it faces.
pub fn fittings(t: MachineType, centre: Vec3, yaw: f32) -> Vec<Placed> {
    use MachineType as M;
    let here = |file| vec![Placed { file, pos: Vec3::ZERO, yaw: 0.0 }];
    let twice = |file| [-3.0, 3.0].map(|x| Placed { file, pos: Vec3::X * x, yaw: 0.0 }).to_vec();
    let [_, tube, stub] = if matches!(t, M::ComputeRiser | M::ComputeTrunk) { COMPUTE } else { POWER };
    let lower = centre.y < LEVEL_HEIGHT / 2.0;
    // only the end west of the bridge draws what crosses it, always towards the east
    let across = |file| if centre.x < BRIDGE_MIDDLE { vec![Placed { file, pos: Vec3::ZERO, yaw: PI - yaw }] } else { Vec::new() };
    match t {
        M::Generator if crate::room::under_a_floor(centre) => here(HOOD),
        M::Generator if crate::room::indoors(centre) => here(FLUE),
        // its four chimneys are the generator's two, twice
        M::TurbineHall if crate::room::under_a_floor(centre) => twice(HOOD),
        M::TurbineHall if crate::room::indoors(centre) => twice(FLUE),
        M::BeltLift | M::BeltLiftExit if lower => here(LIFT_SHAFT),
        M::PowerRiser if lower => here(POWER[0]),
        M::ComputeRiser if lower => here(COMPUTE[0]),
        M::BeltBridge | M::BeltBridgeExit => across(BRIDGE_TUBE),
        M::PowerTrunk | M::ComputeTrunk if !lower => across(tube),
        // through the wall it faces, and under the yard
        M::PowerTrunk | M::ComputeTrunk => vec![Placed { file: stub, pos: Vec3::NEG_Z * (CELL / 2.0), yaw: 0.0 }],
        _ => Vec::new(),
    }
}

/// Somewhere between the second floor and the annex.
const BRIDGE_MIDDLE: f32 = 237.0;

/// What can be seen of an item from outside.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Look {
    #[default]
    Plain,
    /// a defective code block that is not fake-green (that is the joke)
    Bad,
    /// half finished, with a TODO
    Todo,
    /// with more inside than anybody asked for
    Overbuilt,
    /// data that somebody signed for
    Signed,
    /// an application that a check stopped
    Doubted,
    /// an application of somebody whose old boss picked up the phone
    Cleared,
}

impl Look {
    pub fn of(item: &Item) -> Look {
        // what a check found is stamped on the page; that it is fabricated can't be seen
        match item.person.as_ref().filter(|_| item.kind == ItemKind::Application).and_then(|p| p.verdict) {
            Some(Verdict::Doubted | Verdict::Unknown) => return Look::Doubted,
            Some(Verdict::Confirmed) => return Look::Cleared,
            Some(Verdict::Liked) | None => {}
        }
        match item.mark {
            _ if item.defective && !item.fake_green => Look::Bad,
            Some(Mark::Todo) => Look::Todo,
            Some(Mark::Overbuilt) => Look::Overbuilt,
            Some(Mark::Signed) => Look::Signed,
            None => Look::Plain,
        }
    }
}

/// The Blender model of an item on a belt; its origin is at its bottom, on the belt.
pub fn item_model(kind: ItemKind, look: Look) -> Model {
    use ItemKind as K;
    let (file, height) = match kind {
        K::Coal => ("models/item_coal.gltf", 0.52),
        K::Data if look == Look::Signed => ("models/item_data_signed.gltf", 0.28),
        K::Data => ("models/item_data.gltf", 0.24),
        K::Code if look == Look::Bad => ("models/item_code_bad.gltf", 0.50),
        K::Code if look == Look::Todo => ("models/item_code_todo.gltf", 0.50),
        K::Code if look == Look::Overbuilt => ("models/item_code_over.gltf", 1.12),
        K::Code => ("models/item_code.gltf", 0.50),
        K::Feature => ("models/item_feature.gltf", 0.55),
        K::AiFeature => ("models/item_ai_feature.gltf", 0.62),
        K::Integration => ("models/item_integration.gltf", 0.34),
        K::App => ("models/item_app.gltf", 0.89),
        K::EvalReport => ("models/item_eval_report.gltf", 0.14),
        K::Platform => ("models/item_platform.gltf", 0.92),
        K::AgentSuite => ("models/item_agent_suite.gltf", 0.83),
        K::Company => ("models/item_company.gltf", 1.30),
        K::Docs => ("models/item_docs.gltf", 0.70),
        K::Story => ("models/item_story.gltf", 0.08),
        K::Coffee => ("models/item_coffee.gltf", 0.63),
        K::Junior => ("models/person_junior.gltf", crate::people::HEIGHT),
        K::Intermediate => ("models/person_intermediate.gltf", crate::people::HEIGHT),
        K::Senior => ("models/person_senior.gltf", crate::people::HEIGHT),
        K::Bug => ("models/item_bug.gltf", 0.37),
        K::Application if look == Look::Doubted => ("models/item_application_doubted.gltf", 0.06),
        K::Application if look == Look::Cleared => ("models/item_application_cleared.gltf", 0.06),
        K::Application => ("models/item_application.gltf", 0.05),
        K::JobCard => ("models/item_job_card.gltf", 0.05),
        K::Placement => ("models/item_placement.gltf", 0.09),
    };
    model(file, height, [0.0; 3])
}

/// Every kind of item model: the kind, and how it looks.
pub const ITEM_MODELS: [(ItemKind, Look); 27] = [
    (ItemKind::Coal, Look::Plain),
    (ItemKind::Data, Look::Plain),
    (ItemKind::Code, Look::Plain),
    (ItemKind::Code, Look::Bad),
    (ItemKind::Code, Look::Todo),
    (ItemKind::Code, Look::Overbuilt),
    (ItemKind::Data, Look::Signed),
    (ItemKind::Feature, Look::Plain),
    (ItemKind::AiFeature, Look::Plain),
    (ItemKind::Integration, Look::Plain),
    (ItemKind::App, Look::Plain),
    (ItemKind::EvalReport, Look::Plain),
    (ItemKind::Platform, Look::Plain),
    (ItemKind::AgentSuite, Look::Plain),
    (ItemKind::Company, Look::Plain),
    (ItemKind::Docs, Look::Plain),
    (ItemKind::Story, Look::Plain),
    (ItemKind::Coffee, Look::Plain),
    (ItemKind::Junior, Look::Plain),
    (ItemKind::Intermediate, Look::Plain),
    (ItemKind::Senior, Look::Plain),
    (ItemKind::Bug, Look::Plain),
    (ItemKind::Application, Look::Plain),
    (ItemKind::Application, Look::Doubted),
    (ItemKind::Application, Look::Cleared),
    (ItemKind::JobCard, Look::Plain),
    (ItemKind::Placement, Look::Plain),
];

/// A model placed inside an entity's cell: its file, where its origin goes (from the cell's
/// centre) and how far it turns around +Y.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Placed {
    pub file: &'static str,
    pub pos: Vec3,
    pub yaw: f32,
}

const LINE_FILES: [[(&str, &str); 3]; 2] = [
    [
        ("models/line_power_0_hub.gltf", "models/line_power_0_run.gltf"),
        ("models/line_power_1_hub.gltf", "models/line_power_1_run.gltf"),
        ("models/line_power_2_hub.gltf", "models/line_power_2_run.gltf"),
    ],
    [
        ("models/line_compute_0_hub.gltf", "models/line_compute_0_run.gltf"),
        ("models/line_compute_1_hub.gltf", "models/line_compute_1_run.gltf"),
        ("models/line_compute_2_hub.gltf", "models/line_compute_2_run.gltf"),
    ],
];

/// A line cell: a junction box, and a cable tray towards each neighbour in `links` (N, E, S, W)
/// that it joins (half a cell long, so two neighbours' trays meet at the cell edge). Higher tiers
/// carry more, thicker cables.
pub fn line_models(kind: LineType, tier: usize, links: [bool; 4]) -> Vec<Placed> {
    let (hub, run) = LINE_FILES[kind as usize][tier.min(2)];
    let off = line_offset(kind);
    let at = Vec3::new(off, 0.0, off);
    let mut o = vec![Placed { file: hub, pos: at, yaw: 0.0 }];
    for (d, linked) in links.into_iter().enumerate() {
        if linked {
            o.push(Placed { file: run, pos: at, yaw: -(d as f32) * FRAC_PI_2 });
        }
    }
    o
}

/// Height of a building type's model in metres: what a player bumps into.
pub fn height(t: EntityType) -> f32 {
    static HEIGHTS: OnceLock<Vec<f32>> = OnceLock::new();
    match t {
        EntityType::Machine(m) => HEIGHTS.get_or_init(|| {
            MachineType::ALL
                .iter()
                .map(|&m| match machine_model(m) {
                    Some(model) => model.height,
                    None => machine_parts(m).iter().map(|p| p.pos.y + p.scale.y / 2.0).fold(0.0, f32::max),
                })
                .collect()
        })[m.index()],
        EntityType::Belt => 0.4,
        EntityType::Line(_) => 0.4,
    }
}

/// Belts and lines can be walked over; buildings can't.
pub fn solid(t: EntityType) -> bool {
    matches!(t, EntityType::Machine(_))
}
