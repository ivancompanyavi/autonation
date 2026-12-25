//! The places of the client chain (reception, design, research, the product studio...), one constant each: the
//! model made by `crates/game3d/models/chain.py`, how its parts move, where people are in it and its icon.
//! `models::machine_model`, `motion::rig`, `people::crew` and `icons` take them from here.
//!
//! The ports each one has room for are in the hatches of its model: a change of ports needs a change there.

use std::f32::consts::PI;

use autonation_sim::MachineType;
use glam::Vec3;

use crate::models::{HATCH_LAMP, Model, model};
use crate::motion::{Joint, LEDS, Move, ROBOT, SCREEN, SCREEN_A, SCREEN_B, blink, j};
use crate::people::{BARISTA, Carry, GRADUATE, INTERMEDIATE, Job, MANAGER, SENIOR, Worker, on_stool};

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

/// The curtain goes up as the client gets to see the feature. The one post is whoever gives
/// the demo, on the stage; the client and the client's nephew stand and watch (`DEMO_CLIENTS`).
pub const DEMO_ROOM: Workplace = Workplace {
    cells: 2,
    model: model("models/demo_room.gltf", 6.22, HATCH_LAMP),
    rig: &[&[
        j("move_show", Move::Lit),
        j("move_curtain", Move::Shutter),
        spin("move_feature", 0.12),
        blink("move_applause", 0.8, 0.6, 0.0),
        blink("move_bulbs_0", 0.9, 0.67, 0.0),
        blink("move_bulbs_1", 0.9, 0.67, 0.33),
        blink("move_bulbs_2", 0.9, 0.67, 0.67),
    ]],
    crew: &[Worker { file: INTERMEDIATE, pos: Vec3::new(1.55, 0.36, 1.75), yaw: 0.0, job: Job::Stand(Carry::Nothing), seed: 3.6 }],
    icon: "icons/demo_room.png",
};

/// They are no staff: they come with the feature that is on.
pub const DEMO_CLIENTS: [Worker; 2] = [
    Worker { file: BARISTA, pos: Vec3::new(1.15, 0.36, 0.3), yaw: PI, job: Job::Stand(Carry::Mug), seed: 2.2 },
    Worker { file: GRADUATE, pos: Vec3::new(-1.15, 0.36, 0.1), yaw: PI, job: Job::Stand(Carry::Nothing), seed: 5.3 },
];

/// Two posts. Both phones ring at all times, and the tickets go up faster than they come down.
pub const SUPPORT_DESK: Workplace = Workplace {
    cells: 2,
    model: model("models/support_desk.gltf", 7.20, HATCH_LAMP),
    rig: &[&SCREEN_A, &SCREEN_B, &[
        j("move_phone_a", Move::Swing { axis: Vec3::Z, angle: 0.09, hz: 5.0 }),
        j("move_phone_b", Move::Swing { axis: Vec3::Z, angle: 0.09, hz: 4.3 }),
        from("move_ticket_0", 0.2),
        from("move_ticket_1", 0.5),
        from("move_ticket_2", 0.8),
        spin("move_record", 0.55),
        blink("move_on_air", 0.7, 0.6, 0.0),
    ]],
    crew: &[on_stool(BARISTA, 1.9, -0.35, 3.3), on_stool(INTERMEDIATE, -1.9, -0.35, 0.4)],
    icon: "icons/support_desk.png",
};

/// The plan grows on the board, and with it what can go wrong.
pub const WHITEBOARD_ROOM: Workplace = Workplace {
    cells: 2,
    model: model("models/whiteboard_room.gltf", 7.60, HATCH_LAMP),
    rig: &[&[
        from("move_plan_0", 0.12),
        from("move_plan_1", 0.3),
        from("move_plan_2", 0.48),
        from("move_plan_3", 0.66),
        from("move_plan_4", 0.84),
    ]],
    crew: &[Worker { file: SENIOR, pos: Vec3::new(-0.95, 0.36, 2.55), yaw: PI, job: Job::Board, seed: 1.7 }],
    icon: "icons/whiteboard_room.png",
};

/// The pods stand where a place of people stood, so they are as big. They run without anybody.
pub const PRODUCT_POD: Workplace = Workplace {
    cells: 2,
    model: model("models/product_pod.gltf", 7.32, HATCH_LAMP),
    rig: &[&ROBOT, &SCREEN, &LEDS, &FANS, &[
        from("move_idea_0", 0.1),
        from("move_idea_1", 0.35),
        from("move_idea_2", 0.6),
        from("move_idea_3", 0.85),
        blink("move_idea", 0.6, 0.6, 0.0),
    ]],
    crew: &[],
    icon: "icons/product_pod.png",
};

/// All the screens show the same design, a row at a time.
pub const DESIGN_POD: Workplace = Workplace {
    cells: 2,
    model: model("models/design_pod.gltf", 8.05, HATCH_LAMP),
    rig: &[&ROBOT, &SCREEN, &LEDS, &FANS, &[
        from("move_same_0", 0.15),
        from("move_same_1", 0.55),
        j("move_cursor", Move::Stroke { by: Vec3::new(0.0, 0.18, 0.0), cycles: 1.0 }),
    ]],
    crew: &[],
    icon: "icons/design_pod.png",
};

/// It is always typing, and has three things to say.
pub const SUPPORT_CHATBOT: Workplace = Workplace {
    cells: 2,
    model: model("models/support_chatbot.gltf", 7.12, HATCH_LAMP),
    rig: &[&ROBOT, &SCREEN, &LEDS, &FANS, &[
        blink("move_say_0", 0.3, 0.6, 0.0),
        blink("move_say_1", 0.3, 0.6, 0.33),
        blink("move_say_2", 0.3, 0.6, 0.67),
        blink("move_dot_0", 0.8, 0.7, 0.0),
        blink("move_dot_1", 0.8, 0.7, 0.8),
        blink("move_dot_2", 0.8, 0.7, 0.6),
    ]],
    crew: &[],
    icon: "icons/support_chatbot.png",
};

/// The same show, always sold out: a robot shows it to a robot, and the applause is recorded.
pub const DEMO_POD: Workplace = Workplace {
    cells: 2,
    model: model("models/demo_pod.gltf", 7.30, HATCH_LAMP),
    rig: &[&ROBOT, &SCREEN, &LEDS, &FANS, &[
        j("move_show", Move::Lit),
        spin("move_feature", 0.12),
        j("move_clap_a", Move::Swing { axis: Vec3::Y, angle: 0.4, hz: 2.4 }),
        j("move_clap_b", Move::Swing { axis: Vec3::Y, angle: -0.4, hz: 2.4 }),
        from("move_star_0", 0.1),
        from("move_star_1", 0.28),
        from("move_star_2", 0.46),
        from("move_star_3", 0.64),
        from("move_star_4", 0.82),
    ]],
    crew: &[],
    icon: "icons/demo_pod.png",
};

/// The whole of research in one box: papers are written, reviewed and cited without leaving it.
pub const RESEARCH_POD: Workplace = Workplace {
    cells: 2,
    model: model("models/research_pod.gltf", 7.49, HATCH_LAMP),
    rig: &[&ROBOT, &SCREEN, &LEDS, &FANS, &[
        from("move_proof_0", 0.15),
        from("move_proof_1", 0.4),
        from("move_proof_2", 0.65),
        j("move_paper", Move::Stroke { by: Vec3::new(0.0, 0.0, -0.3), cycles: 1.0 }),
        spin("move_orbit_0", 0.21),
        spin("move_orbit_1", -0.16),
        spin("move_orbit_2", 0.27),
    ]],
    crew: &[],
    icon: "icons/research_pod.png",
};

/// The place of a building type, for the ones made in `chain.py`.
pub fn of(t: MachineType) -> Option<&'static Workplace> {
    use MachineType as M;
    let at = match t {
        M::Reception => 0,
        M::DesignStudio => 1,
        M::Lab => 2,
        M::ProductStudio => 3,
        M::DemoRoom => 4,
        M::SupportDesk => 5,
        M::WhiteboardRoom => 6,
        M::ProductAgent => 7,
        M::DesignAgent => 8,
        M::SupportChatbot => 9,
        M::DemoAgent => 10,
        M::ResearchAgent => 11,
        _ => return None,
    };
    Some(&ALL[at])
}

/// What cools the pods.
const FANS: [Joint; 2] = [spin("move_fan_0", 1.2), spin("move_fan_1", 1.3)];

pub static ALL: [Workplace; 12] = [
    RECEPTION, DESIGN_STUDIO, RND_LAB, PRODUCT_STUDIO, DEMO_ROOM, SUPPORT_DESK, WHITEBOARD_ROOM,
    PRODUCT_POD, DESIGN_POD, SUPPORT_CHATBOT, DEMO_POD, RESEARCH_POD,
];
