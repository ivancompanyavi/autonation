//! Who and what moves on Runway Row (`autonation_client::row`), and the moving parts of the library's models.

use autonation_client::crowd::Who;
use autonation_client::{errands, library, row, shop, talk};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use crate::motion::{MotionRes, Person};
use crate::room::Part;
use crate::still::Still;
use crate::world::{DrawSet, ModelSet, Models};
use crate::theme::YELLOW;
use crate::{GameRes, MainCamera};

pub struct RowPlugin;

impl Plugin for RowPlugin {
    fn build(&self, app: &mut App) {
        if row::OPEN {
            app.add_systems(Startup, (spawn_passers.after(ModelSet), spawn_marks)).add_systems(Update, (find_parts, (move_parts, move_machines, read_meters, move_marks).in_set(DrawSet)));
        }
    }
}

/// A machine that drives or flies by, by its number.
#[derive(Component, Clone, Copy)]
enum Machine {
    Rolling(usize),
    Flying(usize),
}

/// A moving node of a library model: where it was made, and what keeps it apart from the others.
#[derive(Component)]
struct LibraryPart {
    rest: Transform,
    seed: f32,
}

fn spawn_passers(mut commands: Commands, models: Res<Models>) {
    for i in 0..row::people_count() {
        commands.spawn((WorldAssetRoot(models.get(row::person_file(i))), Transform::default(), Visibility::Hidden, Person::Passer(i)));
    }
    commands.spawn((WorldAssetRoot(models.get(errands::newcomer_file())), Transform::default(), Visibility::Hidden, Person::Newcomer));
    for (i, file) in row::FLEET.into_iter().enumerate() {
        commands.spawn((WorldAssetRoot(models.get(file)), Transform::default(), Visibility::Hidden, Machine::Rolling(i)));
    }
    for (room, at) in shop::meters() {
        let place = Transform::from_translation(at.pos).with_rotation(Quat::from_rotation_y(at.yaw));
        commands.spawn((WorldAssetRoot(models.get(at.file)), place, Visibility::default(), Meter(room)));
    }
    for i in 0..row::DRONES {
        commands.spawn((WorldAssetRoot(models.get(row::DRONE)), Transform::default(), Visibility::Hidden, Machine::Flying(i)));
    }
}

/// The exclamation mark over somebody who has a job for us, or one to sign for.
#[derive(Component)]
struct Mark(Who);

fn spawn_marks(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let (dot, stroke) = (0.055, 0.3);
    let meshes = [
        (meshes.add(Sphere::new(dot)), dot),
        (meshes.add(ConicalFrustum { radius_top: 0.075, radius_bottom: 0.035, height: stroke }), 2.0 * dot + 0.04 + stroke / 2.0),
        // its upper end is round
        (meshes.add(Sphere::new(0.075)), 2.0 * dot + 0.04 + stroke),
    ];
    // it shines, so that it is as clear in the shade of a house as in the sun
    let material = materials.add(StandardMaterial { base_color: (YELLOW.to_linear() * 2.5).into(), unlit: true, ..default() });
    for who in talk::givers() {
        commands.spawn((Transform::default(), Visibility::Hidden, Mark(who))).with_children(|m| {
            for (mesh, up) in &meshes {
                m.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone()), Transform::from_xyz(0.0, *up, 0.0), NotShadowCaster));
            }
        });
    }
}

fn move_marks(mut game: ResMut<GameRes>, mut marks: Query<(&Mark, &mut Transform, &mut Visibility)>) {
    for (m, mut t, mut vis) in &mut marks {
        let now = talk::mark(&mut game.0, m.0);
        vis.set_if_neq(if now.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let Some(at) = now {
            *t = Transform::from_translation(at.pos).with_rotation(Quat::from_rotation_y(at.yaw)).with_scale(Vec3::splat(at.scale));
        }
    }
}

/// The meter on the wall of a back room.
#[derive(Component)]
struct Meter(&'static row::BackRoom);

/// One of its lights, or its mark, and where it was made.
#[derive(Component)]
struct MeterPart(Transform);

#[allow(clippy::type_complexity)]
fn read_meters(
    mut commands: Commands,
    mut game: ResMut<GameRes>,
    camera: Single<&Transform, (With<MainCamera>, Without<MeterPart>)>,
    meters: Query<&Meter>,
    parents: Query<&ChildOf>,
    added: Query<(Entity, &Name, &Transform), (Added<Name>, Without<MeterPart>)>,
    mut parts: Query<(Entity, &MeterPart, &Name, &mut Transform, &mut Visibility)>,
) {
    let of = |e: Entity| parents.iter_ancestors(e).find_map(|a| meters.get(a).ok());
    for (e, name, rest) in &added {
        if name.starts_with("move_") && of(e).is_some() {
            commands.entity(e).insert(MeterPart(*rest));
        }
    }
    if !row::in_sight(camera.translation) {
        return;
    }
    let now: Vec<_> = meters.iter().map(|m| (m.0.job, shop::reading(&mut game.0, m.0))).collect();
    for (e, part, name, mut t, mut vis) in &mut parts {
        let Some(m) = of(e) else { continue };
        let reading = now.iter().find(|(job, _)| *job == m.0.job).and_then(|(_, r)| r.as_ref());
        let pose = shop::meter_pose(name, reading);
        vis.set_if_neq(if pose.shown { Visibility::Inherited } else { Visibility::Hidden });
        t.set_if_neq(Transform { translation: part.0.translation + part.0.rotation * pose.shift, ..part.0 });
    }
}

/// The campus's own models have no moving parts, so those of anything that belongs to it are the library's.
#[allow(clippy::type_complexity)]
fn find_parts(
    mut commands: Commands,
    added: Query<(Entity, &Name, &Transform), Added<Name>>,
    parents: Query<&ChildOf>,
    owners: Query<&Transform, Or<(With<Part>, With<Machine>)>>,
    machines: Query<&Machine>,
) {
    for (e, name, rest) in &added {
        if !name.starts_with("move_") {
            continue;
        }
        let Some(owner) = parents.iter_ancestors(e).find(|&a| owners.contains(a)) else { continue };
        let seed = match machines.get(owner) {
            Ok(Machine::Rolling(i) | Machine::Flying(i)) => *i as f32,
            Err(_) => owners.get(owner).map_or(0.0, |t| (t.translation.x * 0.37 + t.translation.z * 0.71).rem_euclid(9.0)),
        };
        commands.entity(e).insert(LibraryPart { rest: *rest, seed });
    }
}

#[allow(clippy::type_complexity)]
fn move_parts(motion: Res<MotionRes>, camera: Single<&Transform, (With<MainCamera>, Without<LibraryPart>)>, mut parts: Query<(&LibraryPart, &Name, &ChildOf, &mut Transform, &mut Visibility)>, shown: Query<&InheritedVisibility>) {
    if !row::in_sight(camera.translation) {
        return;
    }
    for (part, name, parent, mut t, mut vis) in &mut parts {
        if shown.get(parent.0).is_ok_and(|v| !v.get()) {
            continue;
        }
        let pose = library::motion(name, motion.0.now(), part.seed);
        vis.set_if_neq(if pose.shown { Visibility::Inherited } else { Visibility::Hidden });
        let rest = &part.rest;
        t.set_if_neq(Transform { translation: rest.translation + rest.rotation * pose.shift, rotation: rest.rotation * pose.turn, scale: rest.scale * pose.scale });
    }
}

fn move_machines(game: Res<GameRes>, motion: Res<MotionRes>, camera: Single<&Transform, (With<MainCamera>, Without<Machine>)>, mut machines: Query<(&Machine, &mut Transform, &mut Visibility)>) {
    let near = row::in_sight(camera.translation);
    let (now, deeds) = (motion.0.now(), game.0.deeds());
    for (m, mut t, mut vis) in &mut machines {
        let there = match *m {
            _ if !near => None,
            Machine::Rolling(i) => game.0.crowd.machine(i, now, deeds),
            Machine::Flying(i) => row::drone(i, now, deeds),
        };
        vis.set_if_neq(if there.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let Some(p) = there {
            *t = Transform::from_translation(p.pos).with_rotation(Quat::from_rotation_y(p.yaw));
        }
    }
}

/// How big the areas are within which the street's still models are joined (metres): with so much detail in
/// each, small ones pay, because more of them are out of view.
pub const TOGETHER: f32 = 32.0;

/// How a piece of the campus is joined: the library's in smaller areas.
pub fn still(file: &str, usual: Still) -> Still {
    if library::card(file).is_some() { Still { within: TOGETHER, ..usual } } else { usual }
}
