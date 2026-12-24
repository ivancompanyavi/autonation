//! The places of the client chain (reception, design, research, the product studio...), one constant each: the
//! model made by `crates/game3d/models/chain.py`, how its parts move, where people are in it and its icon.
//! `models::machine_model`, `motion::rig`, `people::crew` and `icons` take them from here.
//!
//! The ports each one has room for are in the hatches of its model: a change of ports needs a change there.

use std::f32::consts::PI;

use glam::Vec3;

use crate::models::{HATCH_LAMP, Model, model};
use crate::motion::{Joint, Move, SCREEN, SCREEN_A, SCREEN_B, blink, j};
use crate::people::{BARISTA, Carry, GRADUATE, INTERMEDIATE, Job, MANAGER, Worker, on_stool};

/// Everything the client needs to show a building.
#[derive(Clone, Copy, Debug)]
pub struct Workplace {
    /// its footprint is this many cells wide and deep
    pub cells: i32,
    pub model: Model,
    pub rig: &'static [&'static [Joint]],
    /// Where people are. In a building with posts these are its seats, in the order they fill up, and `file` is
    /// only who sits there if nobody says otherwise.
    pub crew: &'static [Worker],
    pub icon: &'static str,
}

/// How a product or a story grows while it is worked on: there from this share of the cycle on.
const fn from(node: &'static str, share: f32) -> Joint {
    j(node, Move::During { from: share, to: 1.0 })
}

const fn spin(node: &'static str, hz: f32) -> Joint {
    j(node, Move::Spin { axis: Vec3::Y, hz })
}

/// Requests come in here: letters fall through the tube, and everybody is number 3. The receptionist belongs to
/// the place: it is no post.
pub const RECEPTION: Workplace = Workplace {
    cells: 2,
    model: model("models/reception.gltf", 7.41, HATCH_LAMP),
    rig: &[&SCREEN, &[
        j("move_big_bell", Move::Swing { axis: Vec3::X, angle: 0.3, hz: 0.45 }),
        j("move_bell", Move::Stroke { by: Vec3::new(0.0, -0.03, 0.0), cycles: 0.5 }),
        // one letter's place in the tube
        j("move_post", Move::Row { gap: Vec3::new(0.0, -0.9, 0.0), hz: 0.4 }),
        j("move_number_0", Move::During { from: 0.0, to: 0.7 }),
        from("move_number_1", 0.7),
    ]],
    crew: &[Worker { file: BARISTA, pos: Vec3::new(0.95, 0.36, 0.85), yaw: 0.0, job: Job::Stand(Carry::Nothing), seed: 0.9 }],
    icon: "icons/reception.png",
};

/// Its model is made in `places.py`. The one post is the person who writes on the board.
pub const PRODUCT_DEPARTMENT_POST: Worker =
    Worker { file: MANAGER, pos: Vec3::new(-0.95, 0.36, 2.65), yaw: PI, job: Job::Board, seed: 4.1 };

/// The design on the easel fills up, from a wireframe to a bigger logo.
pub const DESIGN_STUDIO: Workplace = Workplace {
    cells: 2,
    model: model("models/design_studio.gltf", 7.50, HATCH_LAMP),
    rig: &[&SCREEN, &[
        from("move_wire_0", 0.12),
        from("move_wire_1", 0.28),
        from("move_wire_2", 0.44),
        from("move_wire_3", 0.6),
        from("move_logo", 0.8),
    ]],
    crew: &[on_stool(BARISTA, -1.35, -0.35, 2.7)],
    icon: "icons/design_studio.png",
};

/// Two posts. The theory grows on the blackboard until a paper comes out of the printer.
pub const RND_LAB: Workplace = Workplace {
    cells: 2,
    model: model("models/rnd_lab.gltf", 7.99, HATCH_LAMP),
    rig: &[&SCREEN_A, &SCREEN_B, &[
        from("move_chalk_0", 0.2),
        from("move_chalk_1", 0.45),
        from("move_chalk_2", 0.7),
        j("move_bubbles", Move::Stroke { by: Vec3::new(0.0, 0.14, 0.0), cycles: 0.1 }),
        j("move_flame", Move::Flicker),
        j("move_paper", Move::Stroke { by: Vec3::new(0.0, 0.0, -0.3), cycles: 1.0 }),
        spin("move_orbit_0", 0.21),
        spin("move_orbit_1", -0.16),
        spin("move_orbit_2", 0.27),
    ]],
    crew: &[on_stool(GRADUATE, 1.95, -0.75, 1.2), on_stool(INTERMEDIATE, -1.95, -0.75, 4.6)],
    icon: "icons/rnd_lab.png",
};

/// Whatever the recipe, five blocks and a bow on a turntable, and out through the gate.
pub const PRODUCT_STUDIO: Workplace = Workplace {
    cells: 3,
    model: model("models/product_studio.gltf", 7.90, [-1.75, 0.9, -5.45]),
    rig: &[&[
        j("move_shutter", Move::Shutter),
        spin("move_table", 0.05),
        from("move_block_0", 0.08),
        from("move_block_1", 0.24),
        from("move_block_2", 0.4),
        from("move_block_3", 0.56),
        from("move_block_4", 0.72),
        from("move_bow", 0.86),
        j("move_arm_a", Move::Swing { axis: Vec3::Y, angle: 0.22, hz: 0.31 }),
        j("move_fore_a", Move::Swing { axis: Vec3::Z, angle: 0.05, hz: 0.7 }),
        blink("move_spark_a", 6.0, 0.35, 0.0),
        j("move_arm_b", Move::Swing { axis: Vec3::Y, angle: 0.22, hz: 0.23 }),
        j("move_fore_b", Move::Swing { axis: Vec3::Z, angle: 0.05, hz: 0.55 }),
        blink("move_spark_b", 7.0, 0.3, 0.4),
    ]],
    crew: &[],
    icon: "icons/product_studio.png",
};

pub const ALL: [Workplace; 4] = [RECEPTION, DESIGN_STUDIO, RND_LAB, PRODUCT_STUDIO];

/// What rides the belts between them: the model and the icon of each new item.
pub const ITEMS: [(&str, &str); 4] = [
    ("models/item_request.gltf", "icons/item_request.png"),
    ("models/item_designed_story.gltf", "icons/item_designed_story.png"),
    ("models/item_paper.gltf", "icons/item_paper.png"),
    ("models/item_reviewed_paper.gltf", "icons/item_reviewed_paper.png"),
];
