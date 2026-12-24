//! Moves what hangs in the company's lobby (`autonation_client::lobby`) and the scooter under the player's feet
//! (`autonation_client::gear`).

use autonation_client::{gear, lobby};
use bevy::prelude::*;

use crate::world::{DrawSet, ModelSet, Models};
use crate::{GameRes, MainCamera};

pub struct LobbyPlugin;

impl Plugin for LobbyPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn.after(ModelSet)).add_systems(Update, (find_parts, (read_board, ride).in_set(DrawSet)));
    }
}

#[derive(Component)]
struct Board;

/// A moving part of the board, and where it was made.
#[derive(Component)]
struct BoardPart(Transform);

#[derive(Component)]
struct Scooter;

fn spawn(mut commands: Commands, models: Res<Models>) {
    if let Some(at) = lobby::board() {
        let place = Transform::from_translation(at.pos).with_rotation(Quat::from_rotation_y(at.yaw));
        commands.spawn((WorldAssetRoot(models.get(at.file)), place, Visibility::default(), Board));
    }
    commands.spawn((WorldAssetRoot(models.get(gear::SCOOTER)), Transform::default(), Visibility::Hidden, Scooter));
}

fn find_parts(mut commands: Commands, added: Query<(Entity, &Name, &Transform), Added<Name>>, parents: Query<&ChildOf>, boards: Query<(), With<Board>>) {
    for (e, name, rest) in &added {
        if name.starts_with("move_") && parents.iter_ancestors(e).any(|a| boards.contains(a)) {
            commands.entity(e).insert(BoardPart(*rest));
        }
    }
}

#[allow(clippy::type_complexity)]
fn read_board(
    mut game: ResMut<GameRes>,
    camera: Single<&Transform, (With<MainCamera>, Without<BoardPart>)>,
    mut boards: Query<&mut Visibility, (With<Board>, Without<BoardPart>)>,
    mut parts: Query<(&BoardPart, &Name, &mut Transform, &mut Visibility)>,
) {
    let near = lobby::board_shows(camera.translation);
    for mut vis in &mut boards {
        vis.set_if_neq(if near { Visibility::Inherited } else { Visibility::Hidden });
    }
    if !near {
        return;
    }
    let now = lobby::reading(&mut game.0);
    for (part, name, mut t, mut vis) in &mut parts {
        let pose = lobby::pose(name, &now);
        vis.set_if_neq(if pose.shown { Visibility::Inherited } else { Visibility::Hidden });
        t.set_if_neq(Transform { translation: part.0.translation + part.0.rotation * pose.shift, ..part.0 });
    }
}

fn ride(game: Res<GameRes>, scooter: Single<(&mut Transform, &mut Visibility), With<Scooter>>) {
    let (mut t, mut vis) = scooter.into_inner();
    let now = gear::scooter(&game.0);
    vis.set_if_neq(if now.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    if let Some(at) = now {
        *t = Transform::from_translation(at.pos).with_rotation(Quat::from_rotation_y(at.yaw));
    }
}
