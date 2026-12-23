//! What doesn't move is drawn in few pieces. A room is made of hundreds of models, a line of one for each cell,
//! and each model of one piece for each of its materials: thousands of things for the engine to look at in every
//! frame, for the view and again for every shadow. So the pieces that stand near each other and are of the same
//! material are joined into one. The campus and the town are joined once, when they have loaded. What the player
//! builds is joined when nothing has been built near it for a moment, and comes apart again when some of it goes.
//!
//! Natively only: the copies take some 150 MB of the graphics card's memory, which a browser hasn't got.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use autonation_client::place::{floor_of, level_at};
use autonation_client::room;
use bevy::asset::RenderAssetUsages;
use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::VisibilitySystems::{CalculateBounds, CheckVisibility};
use bevy::gltf::GltfMaterialName;
use bevy::light::NotShadowCaster;
use bevy::platform::time::Instant;
use bevy::prelude::*;
use bevy::world_serialization::WorldInstanceReady;

use crate::look::WEB;

use crate::room::{OnFloor, Part};
use crate::MainCamera;

pub struct StillPlugin;

impl Plugin for StillPlugin {
    fn build(&self, app: &mut App) {
        if !WEB {
            app.init_resource::<Areas>().add_observer(gather::<WorldInstanceReady>).add_observer(leave).add_observer(note_indoors).add_systems(PreUpdate, join).add_systems(PostUpdate, shade_what_is_near.after(CalculateBounds).before(CheckVisibility));
        }
    }
}

/// On a model of which nothing moves but the parts named "move_..." and the belts.
#[derive(Component, Clone, Copy)]
pub struct Still {
    /// How big the areas are (metres) within which things are joined. Small ones are easier to leave out when
    /// they are out of view, big ones make fewer pieces.
    pub within: f32,
    /// it stays for good: once joined, the model itself isn't needed any more
    pub forever: bool,
    /// too low and thin for anybody to miss its shadow
    pub flat: bool,
    /// under a roof: the sun doesn't reach it, so its shadow only matters to who is near it
    pub indoors: bool,
}

/// On a piece under a roof: it casts a shadow only while the eye is near.
#[derive(Component)]
struct Indoors;

/// Metres from the eye.
const SHADE: f32 = 60.0;

/// Triangles of a joined piece: its mesh is on the graphics card only.
#[derive(Component)]
pub struct Joined(pub usize);

/// Seconds without a change before an area is joined: long enough to lay a row of buildings.
const QUIET: f32 = 1.5;
/// Time in one frame after which the rest of the areas wait for the next.
const SPARE: Duration = Duration::from_millis(3);

/// Things that come and go together, near each other.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Place {
    part: Option<Part>,
    /// which floor, for things off the map of the one under it
    floor: Option<i32>,
    /// which back room of a shop
    room: Option<usize>,
    size: u32,
    at: IVec2,
    forever: bool,
}

/// What pieces must have in common to be joined.
#[derive(PartialEq, Eq, Hash)]
struct Kind {
    /// what the material is like: every model file has its own copy of the shared ones
    material: String,
    /// what the mesh knows of each corner
    corners: String,
    flat: bool,
    indoors: bool,
}

struct Piece {
    entity: Entity,
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
    name: Option<GltfMaterialName>,
    /// in the world
    place: Transform,
    flat: bool,
    indoors: bool,
}

#[derive(Default)]
struct Area {
    models: HashMap<Entity, Vec<Piece>>,
    joined: Vec<Entity>,
    /// when something last came or went (none: nothing to do)
    changed: Option<f32>,
    /// the models with parts that move by themselves: those parts stay when the rest is joined for good
    moving: HashSet<Entity>,
}

#[derive(Resource, Default)]
pub struct Areas {
    areas: HashMap<Place, Area>,
    of: HashMap<Entity, Place>,
}

impl Areas {
    /// Nothing is waiting to be joined.
    pub fn at_rest(&self) -> bool {
        self.areas.values().all(|a| a.changed.is_none())
    }
}

/// A model has loaded: remember its pieces.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn gather<Ready: EntityEvent>(
    ready: On<Ready>,
    time: Res<Time<Real>>,
    mut areas: ResMut<Areas>,
    still: Query<&Still>,
    owners: Query<(Option<&Part>, Option<&OnFloor>)>,
    parents: Query<&ChildOf>,
    children: Query<&Children>,
    places: Query<&Transform>,
    names: Query<&Name>,
    pieces: Query<(&Mesh3d, &MeshMaterial3d<StandardMaterial>, Option<&GltfMaterialName>)>,
) {
    let model = ready.event_target();
    let Ok(still) = still.get(model) else { return };
    let place_of = |e: Entity| places.get(e).copied().unwrap_or_default();
    let owner = parents.root_ancestor(model);
    let at = parents.iter_ancestors(model).fold(place_of(model), |t, up| place_of(up) * t);
    let (part, on_floor) = owners.get(owner).unwrap_or((None, None));
    let place = Place {
        part: part.copied(),
        floor: on_floor.map(|_| level_at(place_of(owner).translation.y)),
        room: on_floor.and_then(|f| f.0),
        size: still.within as u32,
        at: (at.translation.xz() / still.within).floor().as_ivec2(),
        forever: still.forever,
    };
    let mut found = Vec::new();
    let mut moving = false;
    let mut todo = vec![(model, at)];
    while let Some((e, t)) = todo.pop() {
        // it moves by itself, or changes its material
        if names.get(e).is_ok_and(|n| n.starts_with("move_")) {
            moving = true;
            continue;
        }
        if let Ok((mesh, material, name)) = pieces.get(e)
            && name.is_none_or(|n| n.0 != "belt")
        {
            found.push(Piece { entity: e, mesh: mesh.0.clone(), material: material.0.clone(), name: name.cloned(), place: t, flat: still.flat, indoors: still.indoors });
        }
        todo.extend(children.get(e).into_iter().flatten().map(|&c| (c, t * place_of(c))));
    }
    areas.of.insert(model, place);
    let area = areas.areas.entry(place).or_default();
    area.models.insert(model, found);
    if moving {
        area.moving.insert(model);
    }
    area.changed = Some(time.elapsed_secs());
}

/// What moves isn't joined, but under a roof its shadow matters as little.
fn note_indoors(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    owners: Query<&Transform, With<OnFloor>>,
    parents: Query<&ChildOf>,
    children: Query<&Children>,
    meshes: Query<&GltfMaterialName, With<Mesh3d>>,
) {
    let Ok(at) = owners.get(parents.root_ancestor(ready.entity)) else { return };
    let inside = room::indoors(at.translation + Vec3::Y);
    for e in children.iter_descendants(ready.entity) {
        let Ok(name) = meshes.get(e) else { continue };
        if name.0 == "belt" {
            // the belt lies in its frame
            commands.entity(e).insert(NotShadowCaster);
        } else if inside && name.0 != "glass" {
            commands.entity(e).insert(Indoors);
        }
    }
}

#[allow(clippy::type_complexity)]
fn shade_what_is_near(
    mut commands: Commands,
    camera: Single<&Transform, With<MainCamera>>,
    pieces: Query<(Entity, &GlobalTransform, &Aabb, Has<NotShadowCaster>), With<Indoors>>,
    added: Query<(), Added<Indoors>>,
    mut last: Local<Vec3>,
) {
    // walking changes little from one frame to the next
    if last.distance(camera.translation) < 2.0 && added.is_empty() {
        return;
    }
    *last = camera.translation;
    for (e, place, bounds, dark) in &pieces {
        let middle = place.transform_point(bounds.center.into());
        let far = middle.distance(camera.translation) - bounds.half_extents.length() > SHADE;
        if far && !dark {
            commands.entity(e).insert(NotShadowCaster);
        } else if !far && dark {
            commands.entity(e).remove::<NotShadowCaster>();
        }
    }
}

/// A model goes: its area comes apart, so that only what is left shows.
fn leave(gone: On<Remove<Still>>, mut commands: Commands, time: Res<Time<Real>>, mut areas: ResMut<Areas>) {
    let Some(place) = areas.of.remove(&gone.entity) else { return };
    let Some(area) = areas.areas.get_mut(&place) else { return };
    area.models.remove(&gone.entity);
    area.changed = Some(time.elapsed_secs());
    if area.joined.is_empty() {
        return;
    }
    for e in area.joined.drain(..) {
        commands.entity(e).try_despawn();
    }
    for p in area.models.values().flatten() {
        // The material as well, though it never left: the renderer forgot it along with the mesh, and only looks
        // at it again when it changes. Without it the piece stays unseen until its area is joined again.
        commands.entity(p.entity).try_insert((Mesh3d(p.mesh.clone()), MeshMaterial3d(p.material.clone())));
    }
}

/// Joins what has come to rest: first the campus and the town, all at once when the last of them is there, then
/// the player's areas, a few in each frame. It goes before anything else in the frame, so that nobody is about to change
/// a piece that goes.
fn join(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut areas: ResMut<Areas>,
    still: Query<(Entity, &Still)>,
    mut meshes: ResMut<Assets<Mesh>>,
    materials: Res<Assets<StandardMaterial>>,
) {
    let now = time.elapsed_secs();
    if areas.at_rest() || still.iter().any(|(e, s)| s.forever && !areas.of.contains_key(&e)) {
        return;
    }
    let forever: Vec<Place> = areas.areas.keys().filter(|p| p.forever).copied().collect();
    if !forever.is_empty() {
        let mut models = HashSet::new();
        for place in forever {
            let Some(area) = areas.areas.remove(&place) else { continue };
            put_together(&mut commands, &place, &area, &mut meshes, &materials);
            for (model, pieces) in area.models {
                if area.moving.contains(&model) {
                    areas.of.remove(&model);
                    commands.entity(model).remove::<Still>();
                    pieces.iter().for_each(|p| {
                        commands.entity(p.entity).remove::<Mesh3d>();
                    });
                } else {
                    models.insert(model);
                }
            }
        }
        for e in models {
            areas.of.remove(&e);
            commands.entity(e).despawn();
        }
        return;
    }
    let started = Instant::now();
    for (place, area) in areas.areas.iter_mut().filter(|(_, a)| a.changed.is_some_and(|t| now - t > QUIET)) {
        area.changed = None;
        let old = std::mem::take(&mut area.joined);
        area.joined = put_together(&mut commands, place, area, &mut meshes, &materials);
        for e in old {
            commands.entity(e).despawn();
        }
        for p in area.models.values().flatten() {
            commands.entity(p.entity).remove::<Mesh3d>();
        }
        if started.elapsed() > SPARE {
            break;
        }
    }
}

/// One piece for each kind there is in the area.
fn put_together(commands: &mut Commands, place: &Place, area: &Area, meshes: &mut Assets<Mesh>, materials: &Assets<StandardMaterial>) -> Vec<Entity> {
    let floor = place.part.map(|p| p.level).or(place.floor).unwrap_or(0);
    let origin = Vec3::new(place.at.x as f32 * place.size as f32, floor_of(floor), place.at.y as f32 * place.size as f32);
    let mut looks: HashMap<AssetId<StandardMaterial>, String> = HashMap::new();
    let mut piles: HashMap<Kind, Vec<&Piece>> = HashMap::new();
    for p in area.models.values().flatten() {
        let (Some(mesh), Some(material)) = (meshes.get(&p.mesh), materials.get(&p.material)) else { continue };
        let material = looks.entry(p.material.id()).or_insert_with(|| format!("{material:?}")).clone();
        let corners = mesh.attributes().map(|(a, _)| a.name).collect::<Vec<_>>().join(" ");
        piles.entry(Kind { material, corners, flat: p.flat, indoors: p.indoors }).or_default().push(p);
    }
    piles
        .into_iter()
        .filter_map(|(kind, pile)| {
            let (mesh, triangles) = joined(&pile, origin, meshes)?;
            let mut e = commands.spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(pile[0].material.clone()),
                Transform::from_translation(origin),
                Joined(triangles),
            ));
            if let Some(name) = &pile[0].name {
                e.insert(name.clone());
            }
            if let Some(part) = place.part {
                e.insert(part);
            }
            if place.floor.is_some() {
                e.insert(OnFloor(place.room));
            }
            if kind.flat {
                e.insert(NotShadowCaster);
            } else if kind.indoors && pile[0].name.as_ref().is_none_or(|n| n.0 != "glass") {
                e.insert(Indoors);
            }
            Some(e.id())
        })
        .collect()
}

fn joined(pieces: &[&Piece], origin: Vec3, meshes: &Assets<Mesh>) -> Option<(Mesh, usize)> {
    let mut all: Option<Mesh> = None;
    for p in pieces {
        let place = Transform { translation: p.place.translation - origin, ..p.place };
        let piece = meshes.get(&p.mesh)?.clone().transformed_by(place);
        match &mut all {
            Some(all) => all.merge(&piece).expect("pieces of one kind fit together"),
            None => all = Some(piece),
        }
    }
    let mut all = all?;
    let triangles = all.indices().map_or(all.count_vertices(), |i| i.len()) / 3;
    all.asset_usage = RenderAssetUsages::RENDER_WORLD;
    Some((all, triangles))
}

#[cfg(test)]
mod tests {
    use bevy::time::TimeUpdateStrategy;

    use super::*;

    /// The engine's own event can't be made by hand.
    #[derive(EntityEvent)]
    struct Loaded(#[event_target] Entity);

    fn building(app: &mut App, x: f32) -> (Entity, Entity) {
        let mesh = app.world_mut().resource_mut::<Assets<Mesh>>().add(Cuboid::default());
        let look = app.world_mut().resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial::default());
        let still = Still { within: 32.0, forever: false, flat: false, indoors: false };
        let model = app.world_mut().spawn((Transform::from_xyz(x, 0.0, 1.0), still)).id();
        let piece = app.world_mut().spawn((Mesh3d(mesh), MeshMaterial3d(look), Transform::default(), ChildOf(model))).id();
        app.world_mut().trigger(Loaded(model));
        (model, piece)
    }

    #[test]
    fn neighbours_are_joined_and_come_apart_when_one_goes() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs(1)))
            .insert_resource(Assets::<Mesh>::default())
            .insert_resource(Assets::<StandardMaterial>::default())
            .init_resource::<Areas>()
            .add_observer(gather::<Loaded>)
            .add_observer(leave)
            .add_systems(PreUpdate, join);
        app.update();
        let shown = |app: &mut App, e: Entity| app.world().get::<Mesh3d>(e).is_some();
        let joined = |app: &mut App| app.world_mut().query::<&Joined>().iter(app.world()).map(|j| j.0).collect::<Vec<_>>();
        let rest = |app: &mut App| (0..5).for_each(|_| app.update());

        let (first, a) = building(&mut app, 2.0);
        let (_, b) = building(&mut app, 6.0);
        assert!(shown(&mut app, a) && shown(&mut app, b));
        rest(&mut app);
        assert_eq!(joined(&mut app), [24]);
        assert!(!shown(&mut app, a) && !shown(&mut app, b), "drawn twice");

        // a new one shows by itself until it is joined too
        let (_, c) = building(&mut app, 10.0);
        assert!(shown(&mut app, c) && joined(&mut app) == [24]);
        rest(&mut app);
        assert_eq!(joined(&mut app), [36]);

        let material_set = |app: &App| app.world().entity(b).get_change_ticks::<MeshMaterial3d<StandardMaterial>>().unwrap().changed;
        let before = material_set(&app);
        app.update();
        app.world_mut().entity_mut(first).despawn();
        app.world_mut().flush();
        assert!(joined(&mut app).is_empty() && shown(&mut app, b) && shown(&mut app, c), "what is left shows at once");
        assert_ne!(material_set(&app), before, "the renderer draws a mesh that came back only once its material is set again");
        rest(&mut app);
        assert_eq!(joined(&mut app), [24]);
    }
}
