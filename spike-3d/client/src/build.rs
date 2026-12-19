//! The build tool: aim at a cell, see a ghost, rotate, place, remove.
//! The sim decides what may be built; this only aims and queues actions.

use bevy::input::mouse::AccumulatedMouseScroll;
use bevy::prelude::*;
use bevy::window::CursorOptions;
use spike_sim::config::{CELL_METRES, def};
use spike_sim::{Action, Dir, Kind};

use crate::SimRes;
use crate::look::Palette;
use crate::player::{Grab, MainCamera, Player, ViewMode, body_cells, is_playing};
use crate::touch::TouchInput;
use crate::world::{footprint_centre, yaw};

pub struct BuildPlugin;

impl Plugin for BuildPlugin {
    fn build(&self, app: &mut App) {
        // Start with the empty hand: nothing gets built until the player picks a building.
        app.insert_resource(Tool { slot: 0, dir: Dir::E, painted: None, selected: None })
            .init_resource::<Target>()
            .add_systems(Startup, spawn_ghost)
            .add_systems(Update, (pick_tool, aim, act, draw_ghost).chain().after(crate::player::PlayerSet));
    }
}

/// Hotbar slots: 0 is the empty hand (inspect), then one per building.
pub const SLOTS: [Option<Kind>; 7] = [
    None,
    Some(Kind::Belt),
    Some(Kind::DataMine),
    Some(Kind::Coder),
    Some(Kind::Reviewer),
    Some(Kind::ShipIt),
    Some(Kind::Trash),
];
const REACH: f32 = 16.0;
const OVERHEAD_REACH: f32 = 450.0;

#[derive(Resource)]
pub struct Tool {
    pub slot: usize,
    pub dir: Dir,
    /// Last anchor a held click or a dragged finger built on, for laying runs.
    painted: Option<(i32, i32)>,
    /// With the empty hand: the cell of the building last clicked or tapped (inspected).
    pub selected: Option<(i32, i32)>,
}

impl Tool {
    pub fn kind(&self) -> Option<Kind> {
        SLOTS[self.slot]
    }

    /// R or the Rotate button: turns the selected building when holding nothing, otherwise
    /// the building about to be placed.
    pub fn rotate(&mut self, sim: &mut SimRes) {
        match (self.kind(), self.selected) {
            (None, Some((x, z))) => sim.0.queue(Action::Rotate { x, z }),
            _ => self.dir = self.dir.cw(),
        }
    }
}

/// What the crosshair points at.
#[derive(Resource, Default)]
pub struct Target {
    /// Ground cell under the crosshair, or the cell of the building it hits.
    pub cell: Option<(i32, i32)>,
    /// Anchor for the selected building, centred on the cell.
    pub anchor: Option<(i32, i32)>,
    pub can_place: bool,
}

fn pick_tool(
    keys: Res<ButtonInput<KeyCode>>,
    scroll: Res<AccumulatedMouseScroll>,
    mode: Res<ViewMode>,
    mut tool: ResMut<Tool>,
    mut sim: ResMut<SimRes>,
) {
    let digits = [
        KeyCode::Digit0,
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
    ];
    for (i, k) in digits.iter().enumerate() {
        if keys.just_pressed(*k) {
            tool.slot = i;
        }
    }
    // The wheel zooms the overhead camera; on foot it cycles the hotbar.
    if *mode != ViewMode::Walk {
    } else if scroll.delta.y > 0.0 {
        tool.slot = (tool.slot + SLOTS.len() - 1) % SLOTS.len();
    } else if scroll.delta.y < 0.0 {
        tool.slot = (tool.slot + 1) % SLOTS.len();
    }
    if keys.just_pressed(KeyCode::KeyR) {
        tool.rotate(&mut sim);
    }
}

/// March along the aim ray (the crosshair on foot, the mouse cursor overhead): the first
/// solid building or the ground is the target.
fn aim(
    sim: Res<SimRes>,
    mode: Res<ViewMode>,
    tool: Res<Tool>,
    player: Single<&Player>,
    camera: Single<(&Camera, &GlobalTransform, &Transform), With<MainCamera>>,
    window: Single<&Window>,
    over_ui: Query<&bevy::picking::hover::Hovered, With<crate::hud::TouchTarget>>,
    touch: Res<TouchInput>,
    mut target: ResMut<Target>,
) {
    *target = Target::default();
    let (cam, global, transform) = *camera;
    let (origin, dir, reach) = match *mode {
        ViewMode::Walk => (transform.translation, transform.forward().as_vec3(), REACH),
        ViewMode::Overhead => {
            // On a touch screen, aim where the last finger was; with a mouse, at the cursor.
            let point = if touch.seen {
                touch.aim
            } else {
                if over_ui.iter().any(|h| h.get()) {
                    return;
                }
                window.cursor_position()
            };
            let Some(ray) = point.and_then(|p| cam.viewport_to_world(global, p).ok()) else {
                return;
            };
            (ray.origin, ray.direction.as_vec3(), OVERHEAD_REACH)
        }
    };
    let mut hit = None;
    let mut t = 0.0;
    while t < reach {
        let p = origin + dir * t;
        let cell = ((p.x / CELL_METRES).floor() as i32, (p.z / CELL_METRES).floor() as i32);
        if let Some(h) = sim.0.solid_height(cell.0, cell.1) {
            if p.y < h {
                hit = Some((cell, true));
                break;
            }
        }
        if p.y <= 0.0 {
            hit = Some((cell, false));
            break;
        }
        t += 0.08;
    }
    let Some((cell, on_building)) = hit else { return };
    target.cell = Some(cell);
    if let (Some(kind), false) = (tool.kind(), on_building) {
        let size = def(kind).size;
        let anchor = (cell.0 - (size - 1) / 2, cell.1 - (size - 1) / 2);
        let on_me = *mode == ViewMode::Walk
            && body_cells(player.feet)
            .any(|(x, z)| x >= anchor.0 && x < anchor.0 + size && z >= anchor.1 && z < anchor.1 + size);
        target.anchor = Some(anchor);
        target.can_place = sim.0.can_place(kind, anchor.0, anchor.1).is_ok() && !on_me;
    }
}

fn act(
    mouse: Res<ButtonInput<MouseButton>>,
    cursor: Single<&CursorOptions>,
    grab: Res<Grab>,
    mode: Res<ViewMode>,
    target: Res<Target>,
    touch: Res<TouchInput>,
    mut tool: ResMut<Tool>,
    mut sim: ResMut<SimRes>,
) {
    // A tap is a click, a long press a right click, a belt finger a held left button.
    let pressed = mouse.pressed(MouseButton::Left) || touch.painting;
    let just_pressed = mouse.just_pressed(MouseButton::Left) || touch.tap || touch.paint_started;
    let remove = mouse.just_pressed(MouseButton::Right) || touch.remove;
    let active = match *mode {
        ViewMode::Walk => is_playing(&cursor) && !grab.just_grabbed,
        // Overhead, `aim` already found no target while the cursor is over the HUD.
        ViewMode::Overhead => true,
    };
    if !active {
        tool.painted = None;
        return;
    }
    if !pressed {
        tool.painted = None;
    }
    if remove {
        if let Some((x, z)) = target.cell {
            sim.0.queue(Action::Remove { x, z });
        }
    }
    let Some(kind) = tool.kind() else {
        // The empty hand selects what it clicks (to inspect or rotate it); empty ground clears it.
        if just_pressed {
            tool.selected = target.cell.filter(|&(x, z)| sim.0.entity_at(x, z).is_some());
        }
        return;
    };
    let Some(anchor) = target.anchor else { return };
    // Holding the button (or dragging a finger) lays one copy on every free spot it crosses.
    let paint = pressed && tool.painted.is_some_and(|c| c != anchor);
    if paint && kind == Kind::Belt {
        // Walk from the last painted cell to this one a cell at a time, so a fast swipe (or a
        // slow frame) still lays an unbroken run; each belt points along the way it was laid.
        let mut at = tool.painted.unwrap();
        while at != anchor {
            let d = if at.0 != anchor.0 {
                if anchor.0 > at.0 { Dir::E } else { Dir::W }
            } else if anchor.1 > at.1 {
                Dir::S
            } else {
                Dir::N
            };
            let (dx, dz) = d.delta();
            at = (at.0 + dx, at.1 + dz);
            tool.dir = d;
            if sim.0.can_place(kind, at.0, at.1).is_ok() {
                sim.0.queue(Action::Place { kind, x: at.0, z: at.1, dir: d });
            }
        }
    } else if (just_pressed || paint) && target.can_place {
        sim.0.queue(Action::Place { kind, x: anchor.0, z: anchor.1, dir: tool.dir });
    }
    if pressed {
        tool.painted = Some(anchor);
    }
}

#[derive(Component)]
struct Ghost;

#[derive(Component)]
struct Highlight;

fn spawn_ghost(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, palette: Res<Palette>) {
    let cube = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    commands.spawn((Mesh3d(cube.clone()), MeshMaterial3d(palette.ghost_ok.clone()), Transform::default(), Visibility::Hidden, Ghost));
    commands.spawn((Mesh3d(cube), MeshMaterial3d(palette.highlight.clone()), Transform::default(), Visibility::Hidden, Highlight));
}

fn draw_ghost(
    params: Res<crate::params::Params>,
    tool: Res<Tool>,
    target: Res<Target>,
    sim: Res<SimRes>,
    palette: Res<Palette>,
    mut ghost: Single<(&mut Transform, &mut Visibility, &mut MeshMaterial3d<StandardMaterial>), (With<Ghost>, Without<Highlight>)>,
    mut highlight: Single<(&mut Transform, &mut Visibility), (With<Highlight>, Without<Ghost>)>,
) {
    let (gt, gv, gm) = &mut *ghost;
    **gv = Visibility::Hidden;
    *highlight.1 = Visibility::Hidden;
    if params.recording() {
        return;
    }
    if let (Some(kind), Some(anchor)) = (tool.kind(), target.anchor) {
        let d = def(kind);
        let h = d.height_m.max(0.4);
        let c = footprint_centre(anchor.0, anchor.1, d.size);
        **gt = Transform::from_translation(c + Vec3::Y * h / 2.0)
            .with_rotation(yaw(tool.dir))
            .with_scale(Vec3::new(d.size as f32 * CELL_METRES * 0.96, h, d.size as f32 * CELL_METRES * 0.96));
        gm.0 = if target.can_place { palette.ghost_ok.clone() } else { palette.ghost_bad.clone() };
        **gv = Visibility::Visible;
    } else if let Some(e) = tool.selected.or(target.cell).and_then(|(x, z)| sim.0.entity_at(x, z)) {
        let d = def(e.kind);
        let h = d.height_m.max(0.4) + 0.1;
        let c = footprint_centre(e.x, e.z, d.size);
        *highlight.0 = Transform::from_translation(c + Vec3::Y * h / 2.0)
            .with_scale(Vec3::new(d.size as f32 * CELL_METRES + 0.1, h, d.size as f32 * CELL_METRES + 0.1));
        *highlight.1 = Visibility::Visible;
    }
}
