//! The 3D client's logic, headless: walking, aiming, building, the Research window and saves.

use autonation_client::menu::Act;
use autonation_client::saves::{Memory, Place};
use autonation_client::capture::{Params, VIEWPOINTS, apply_viewpoint, start};
use autonation_client::hud::hud;
use autonation_client::models::{CELL, height, machine_parts};
use autonation_client::scene::{drawn, items, moods, port_marks};
use autonation_client::{Command, Game, Input, Start, View};
use autonation_sim::{EntityType, Layer, MachineType};
use glam::{Vec2, Vec3};

fn frame(g: &mut Game, input: Input) {
    g.frame(&Input { dt: 0.05, pointer_locked: true, ..input }, &mut Memory::default());
}

fn idle(g: &mut Game, frames: usize) {
    for _ in 0..frames {
        frame(g, Input::default());
    }
}

/// Stand at cell (x, y), looking north and down at the cell about one ahead.
fn stand(g: &mut Game, x: f32, y: f32) {
    g.player.feet = Vec3::new(x * CELL, 0.0, y * CELL);
    g.player.yaw = 0.0;
    g.player.pitch = -0.35;
}

fn pick(g: &mut Game, ty: EntityType) {
    frame(g, Input { commands: vec![Command::Hold(ty)], ..Input::default() });
    assert_eq!(g.hand, Some(ty), "buildable");
}

fn click(g: &mut Game) {
    frame(g, Input { primary_pressed: true, primary_held: true, ..Input::default() });
    frame(g, Input::default());
}

#[test]
fn every_building_has_a_model_with_a_height() {
    for t in MachineType::ALL {
        assert!(!machine_parts(t).is_empty(), "{t:?}");
        let h = height(EntityType::Machine(t));
        assert!(h > if autonation_sim::config::building(t).small { 0.3 } else { 0.5 } && h < 12.0, "{t:?} is {h} m tall");
        // buildings dwarf a person (eye height 1.7 m); one-cell desk jobs stay human-size
        if autonation_sim::config::building(t).size >= 2 {
            assert!(h > 3.5, "{t:?} is only {h} m tall");
        }
    }
}

#[test]
fn builds_where_the_crosshair_points_and_pays_for_it() {
    let mut g = Game::new(Start::Tutorial(7));
    let cash = g.sim.state().company.cash;
    stand(&mut g, 10.5, 7.5);
    pick(&mut g, EntityType::Machine(MachineType::University));
    let anchor = g.target.anchor.expect("aims at the ground");
    assert_eq!(g.target.blocked, None);
    click(&mut g);
    let e = g.sim.entity_at(anchor.0, anchor.1, Layer::Building).expect("built").clone();
    assert_eq!(e.ty(), EntityType::Machine(MachineType::University));
    assert!(g.sim.state().company.cash < cash);
}

#[test]
fn walls_stop_the_player() {
    let mut g = Game::new(Start::SeriesA);
    // Walk north into the assembler (cells 43-45, 7-9) from just south of it.
    stand(&mut g, 44.5, 10.6);
    g.player.pitch = 0.0;
    for _ in 0..40 {
        frame(&mut g, Input { wish: Vec2::new(0.0, 1.0), ..Input::default() });
    }
    assert!(g.player.feet.z > 10.0 * CELL, "walked into the assembler: z = {}", g.player.feet.z);
}

#[test]
fn holding_the_button_lays_an_unbroken_belt_run() {
    let mut g = Game::new(Start::Sandbox(3));
    stand(&mut g, 30.5, 30.5);
    pick(&mut g, EntityType::Belt);
    let first = g.target.anchor.unwrap();
    frame(&mut g, Input { primary_pressed: true, primary_held: true, ..Input::default() });
    // Turn right while holding: the crosshair sweeps east along the row.
    for _ in 0..20 {
        frame(&mut g, Input { primary_held: true, mouse: Vec2::new(-12.0, 0.0), ..Input::default() });
        g.player.yaw = g.player.yaw.min(0.0);
        let f = g.player.feet;
        // keep looking at the same row: slide east instead of turning
        g.player.feet = Vec3::new(f.x + 0.2 * CELL, 0.0, f.z);
        g.player.yaw = 0.0;
    }
    idle(&mut g, 3);
    let last = g.target.anchor.unwrap();
    assert!(last.0 > first.0 + 2, "swept from {first:?} to {last:?}");
    for x in first.0..=last.0 {
        let e = g.sim.entity_at(x, first.1, Layer::Building).unwrap_or_else(|| panic!("gap at {x}")).clone();
        assert_eq!(e.ty(), EntityType::Belt);
    }
}

#[test]
fn research_window_buys_upgrades_and_hud_reads_the_sim() {
    let mut g = Game::new(Start::SeriesA);
    frame(&mut g, Input { commands: vec![Command::ToggleResearch], ..Input::default() });
    let h = hud(&mut g, false);
    let sections = h.research.expect("open");
    let buy = sections
        .iter()
        .flat_map(|s| &s.buttons)
        .find(|b| b.enabled && matches!(b.command, Command::Buy(_)))
        .expect("an upgrade to buy in a sandbox")
        .command
        .clone();
    let Command::Buy(id) = buy.clone() else { unreachable!() };
    frame(&mut g, Input { commands: vec![buy], ..Input::default() });
    idle(&mut g, 2);
    assert!(g.sim.state().upgrades.contains(&id));
    assert!(h.top.stats.iter().any(|s| s.label == "Valuation" && s.value.starts_with('$')));
    assert!(h.hotbar.len() > 10);
}

#[test]
fn the_inspector_describes_what_the_crosshair_points_at() {
    let mut g = Game::new(Start::SeriesA);
    g.sim.run(600);
    apply_viewpoint(&mut g, "copilot");
    idle(&mut g, 1);
    let h = hud(&mut g, false);
    let i = h.inspector.expect("aims at something");
    assert!(!i.title.is_empty() && !i.status.is_empty() && !i.facts.is_empty(), "{i:?}");
}

#[test]
fn saves_and_loads() {
    let mut g = Game::new(Start::SeriesA);
    g.sim.run(200);
    let mut store = Memory::default();
    let tick = g.sim.state().tick;
    g.frame(&Input { dt: 0.0, commands: vec![Command::Save, Command::Menu(Act::SaveTo(2))], ..Input::default() }, &mut store);
    g.frame(&Input { dt: 0.05, commands: vec![Command::Start(Start::Sandbox(1))], ..Input::default() }, &mut store);
    assert!(g.sim.state().entities.is_empty());
    g.frame(&Input { dt: 0.0, commands: vec![Command::Load, Command::Menu(Act::Load(Place::Slot(2)))], ..Input::default() }, &mut store);
    assert_eq!(g.sim.state().tick, tick);
}

#[test]
fn the_scene_mirrors_the_sim() {
    let mut g = Game::new(Start::SeriesA);
    g.sim.run(1200);
    assert_eq!(drawn(&g.sim).len(), g.sim.state().entities.len());
    assert!(!items(&g.sim, 0.5).is_empty(), "items ride the belts");
    assert!(!moods(&mut g.sim).is_empty());
    let id = g.sim.state().entities.values().find_map(|e| e.as_machine().map(|m| m.id)).unwrap();
    assert!(!port_marks(&g.sim, id).is_empty());
}

#[test]
fn time_runs_at_twenty_ticks_a_second_and_pauses() {
    let mut g = Game::new(Start::SeriesA);
    idle(&mut g, 20); // one second
    assert_eq!(g.sim.state().tick, 20);
    frame(&mut g, Input { commands: vec![Command::Pause], ..Input::default() });
    let t = g.sim.state().tick;
    idle(&mut g, 20);
    assert_eq!(g.sim.state().tick, t);
}

#[test]
fn capture_viewpoints_freeze_the_world() {
    for v in VIEWPOINTS {
        let p = Params::read(|k| match k {
            "capture" => Some(v.to_string()),
            "ticks" => Some("100".into()),
            _ => None,
        });
        let mut g = start(&p);
        assert_eq!(g.view == View::Overhead, v.starts_with("map"));
        let t = g.sim.state().tick;
        idle(&mut g, 5);
        assert_eq!(g.sim.state().tick, t, "{v}");
    }
}

/// Every mesh of a model and where its node puts it (a moving part's node sits at its pivot).
fn placed_meshes(gltf: &serde_json::Value) -> Vec<(usize, glam::Mat4)> {
    fn walk(gltf: &serde_json::Value, node: &serde_json::Value, outer: glam::Mat4, out: &mut Vec<(usize, glam::Mat4)>) {
        let node = &gltf["nodes"][node.as_u64().unwrap() as usize];
        let num = |key: &str, i: usize, or: f32| node[key][i].as_f64().map_or(or, |v| v as f32);
        let turn = glam::Quat::from_xyzw(num("rotation", 0, 0.0), num("rotation", 1, 0.0), num("rotation", 2, 0.0), num("rotation", 3, 1.0));
        let at = outer * glam::Mat4::from_rotation_translation(turn, Vec3::from_array(std::array::from_fn(|i| num("translation", i, 0.0))));
        out.extend(node["mesh"].as_u64().map(|m| (m as usize, at)));
        for child in node["children"].as_array().into_iter().flatten() {
            walk(gltf, child, at, out);
        }
    }
    let mut out = Vec::new();
    for root in gltf["scenes"][0]["nodes"].as_array().unwrap() {
        walk(gltf, root, glam::Mat4::IDENTITY, &mut out);
    }
    out
}

/// The Blender models exist, and the heights and lamps in `models.rs` match the files.
#[test]
fn blender_models_match_their_files() {
    use autonation_client::models::{ITEM_MODELS, item_model};
    use autonation_client::workplaces;
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../game3d/assets");
    // the places of the client chain have a model before the sim has a building for them
    let mut files = autonation_client::models::model_files();
    files.extend(workplaces::ALL.iter().map(|w| w.model.file));
    files.extend(workplaces::ITEMS.map(|(file, _)| file));
    for file in files {
        let path = assets.join(file);
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{file}: {e}"));
        let gltf: serde_json::Value = serde_json::from_str(&text).unwrap();
        let mut top = f64::MIN;
        let mut half = 0.0f64;
        for (mesh, at) in placed_meshes(&gltf) {
            for prim in gltf["meshes"][mesh]["primitives"].as_array().unwrap() {
                let acc = &gltf["accessors"][prim["attributes"]["POSITION"].as_u64().unwrap() as usize];
                let corner = |end: &str| at.transform_point3(Vec3::from_array(std::array::from_fn(|i| acc[end][i].as_f64().unwrap() as f32)));
                for c in [corner("min"), corner("max")] {
                    top = top.max(c.y as f64);
                    half = half.max(c.x.abs() as f64).max(c.z.abs() as f64);
                }
            }
        }
        // every image it uses is there too
        for img in gltf["images"].as_array().into_iter().flatten() {
            let uri = img["uri"].as_str().unwrap();
            assert!(path.parent().unwrap().join(uri).exists(), "{file}: missing {uri}");
        }
        let model = MachineType::ALL
            .iter()
            .filter_map(|&t| autonation_client::models::machine_model(t).map(|m| (t, m)))
            .find(|(_, m)| m.file == file);
        if let Some((t, m)) = model {
            assert!((top - m.height as f64).abs() < 0.05, "{file} is {top} m tall, models.rs says {}", m.height);
            // inside its footprint, lamp included
            let size = autonation_sim::config::building(t).size as f64 * if autonation_sim::config::building(t).small { 1.0 } else { CELL as f64 };
            assert!(half <= size / 2.0 + 0.01, "{file} reaches {half} m from its centre, footprint {size} m");
            assert!(m.lamp[0].abs() as f64 <= size / 2.0 && m.lamp[2].abs() as f64 <= size / 2.0, "{file} lamp outside");
        }
        if let Some(w) = workplaces::ALL.iter().find(|w| w.model.file == file) {
            assert!((top - w.model.height as f64).abs() < 0.05, "{file} is {top} m tall, workplaces.rs says {}", w.model.height);
            assert!(half <= w.cells as f64 * CELL as f64 / 2.0 + 0.01, "{file} reaches {half} m from its centre");
        }
        if workplaces::ITEMS.iter().any(|&(f, _)| f == file) {
            assert!(half <= 0.65, "{file} is {} m wide", half * 2.0);
        }
        // items fit on a belt (1.2 m wide) and are as tall as models.rs says
        if let Some(&(k, look)) = ITEM_MODELS.iter().find(|&&(k, look)| item_model(k, look).file == file) {
            let m = item_model(k, look);
            assert!((top - m.height as f64).abs() < 0.05, "{file} is {top} m tall, models.rs says {}", m.height);
            assert!(half <= 0.65, "{file} is {} m wide", half * 2.0);
        }
        // a cable tray runs from its junction box to the cell edge, where the neighbour's meets it
        if file.ends_with("_run.gltf") {
            let reach = -gltf["accessors"].as_array().unwrap().iter().filter_map(|a| a["min"][2].as_f64()).fold(0.0, f64::min);
            assert!((reach - CELL as f64 / 2.0).abs() < 0.01, "{file} runs {reach} m");
        }
    }
}

/// The rooms: walls, props, gates, stairs and the bridge.
mod the_campus {
    use super::*;
    use autonation_client::place::{LEVEL_HEIGHT, corner};
    use autonation_client::player::Player;
    use autonation_client::room::{self, Deeds, When};
    use autonation_sim::config::{AREAS, GATES, LEVEL_ROWS};
    use autonation_sim::scenarios::{GarageLineOptions, garage_line, junction_line, seed_line, series_a_line};

    fn walk(g: &mut Game, yaw: f32, frames: usize) {
        g.player.yaw = yaw;
        g.player.pitch = 0.0;
        for _ in 0..frames {
            frame(g, Input { wish: Vec2::new(0.0, 1.0), sprint: true, ..Input::default() });
        }
    }

    #[test]
    fn a_new_game_starts_inside() {
        for start in [Start::Tutorial(1), Start::Sandbox(1), Start::Garage, Start::Seed, Start::SeriesA, Start::Junctions, Start::Products, Start::Company] {
            let g = Game::new(start);
            let f = g.player.feet;
            assert!(room::indoors(f + Vec3::Y), "{start:?} starts at {f}");
            assert!(!room::blocked(Vec2::new(f.x, f.z), f.y, autonation_client::player::RADIUS, g.deeds()), "{start:?} starts in a wall");
        }
    }

    #[test]
    fn the_lines_of_the_last_rounds_start_in_the_yard() {
        for start in [Start::Halls, Start::AfterIpo] {
            let g = Game::new(start);
            let f = g.player.feet;
            assert_eq!(autonation_sim::areas::area_at((f.x / CELL) as i32, (f.z / CELL) as i32).map(|a| a.id), Some("campus-yard"));
            assert!(!room::indoors(f + Vec3::Y) && !room::blocked(Vec2::new(f.x, f.z), f.y, autonation_client::player::RADIUS, g.deeds()));
        }
    }

    #[test]
    fn walls_keep_the_player_in_and_gates_let_them_out() {
        let mut g = Game::new(Start::Sandbox(1));
        let garage = room::campus().rooms[0];
        let (lo, hi) = (garage.lo, garage.hi);
        let half_pi = std::f32::consts::FRAC_PI_2;
        for (yaw, x, y) in [(0.0, 10.5, 8.0), (half_pi, 10.5, 9.0), (2.0 * half_pi, 4.5, 8.0), (-half_pi, 10.5, 9.0)] {
            stand(&mut g, x, y);
            walk(&mut g, yaw, 200);
            let f = g.player.feet;
            assert!(f.x > lo.x && f.x < hi.x && f.z > lo.z && f.z < hi.z, "walked out through a wall to {f}");
        }
        stand(&mut g, 16.0, 4.5);
        walk(&mut g, -half_pi, 100);
        assert!(g.player.feet.x > hi.x + 5.0, "the gate to the office hall is shut: {}", g.player.feet);
        stand(&mut g, 11.8, 7.0);
        walk(&mut g, 2.0 * half_pi, 100);
        assert!(g.player.feet.z > hi.z + 5.0, "the south gate is shut: {}", g.player.feet);
    }

    #[test]
    fn the_room_opens_where_the_sim_has_its_gate() {
        // every cell of the gate to the office hall is clear of walls, and the cells beside it are not
        let gate = GATES.iter().find(|g| g.between == ["garage", "office-hall"]).unwrap();
        let wall = room::campus().rooms[0].hi.x + 0.3;
        let clear = |row: i32| !room::blocked(Vec2::new(wall, (row as f32 + 0.5) * CELL), 0.0, 0.8, Deeds::ALL);
        let open: Vec<i32> = (0..AREAS[0].height).filter(|&y| clear(y)).collect();
        assert_eq!(open, (gate.y..gate.y + gate.height).collect::<Vec<_>>());
    }

    #[test]
    fn nothing_is_built_into_a_wall() {
        let mut g = Game::new(Start::Sandbox(1));
        stand(&mut g, 17.5, 8.5);
        g.player.yaw = -std::f32::consts::FRAC_PI_2;
        g.player.pitch = -0.16;
        pick(&mut g, EntityType::Machine(MachineType::Trash));
        assert_eq!(g.target.anchor.map(|a| a.0), Some(20));
        assert_eq!(g.target.blocked.as_deref(), Some("The wall is in the way"));
    }

    #[test]
    fn the_sample_lines_stand_whole_in_areas_of_the_campus() {
        let pieces = |s: Start| s.sim().state().entities.len();
        assert_eq!(pieces(Start::Garage), garage_line(&GarageLineOptions::default()).state().entities.len());
        assert_eq!(pieces(Start::SeriesA), series_a_line(42).state().entities.len());
        assert_eq!(pieces(Start::Seed), seed_line(42).state().entities.len());
        assert_eq!(pieces(Start::Junctions), junction_line(42).state().entities.len());
    }

    #[test]
    fn walls_hide_the_yard_from_the_build_tool() {
        let mut g = Game::new(Start::Sandbox(1));
        stand(&mut g, 19.0, 9.0);
        g.player.yaw = -std::f32::consts::FRAC_PI_2;
        g.player.pitch = -0.1;
        idle(&mut g, 1);
        assert_eq!(g.target.cell, None);
    }

    #[test]
    fn its_models_exist_and_props_stay_clear_of_the_grid_and_each_other() {
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../game3d/assets");
        for f in room::model_files() {
            assert!(assets.join(f).exists(), "{f}");
        }
        for r in &room::campus().rooms {
            for what in ["diffuse", "specular", "volume"] {
                assert!(assets.join(r.light(what)).exists(), "{} has no baked light", r.area.id);
            }
        }
        // blocks never reach into a cell that can be built on, except the hoarding round the yard
        for a in AREAS {
            let (lo, hi) = (corner(a.x, a.row()), corner(a.x, a.row()) + Vec3::new(a.width as f32, 1.0, a.height as f32) * CELL);
            for b in room::campus().blocks.iter().filter(|b| b.when != When::ForSale("campus-yard")) {
                let clear = b.hi.x < lo.x + 0.01 || b.lo.x > hi.x - 0.01 || b.hi.z < lo.z + 0.01 || b.lo.z > hi.z - 0.01 || b.hi.y <= lo.y || b.lo.y > lo.y + 4.0;
                assert!(clear, "{b:?} stands on a cell of the {}", a.name);
            }
        }
    }

    /// Walk a way through the campus, from spot to spot (metres).
    fn follow(g: &mut Game, way: &[(f32, f32)]) {
        for &(x, z) in way {
            let to = Vec2::new(x, z);
            for _ in 0..600 {
                let at = Vec2::new(g.player.feet.x, g.player.feet.z);
                if at.distance(to) < 0.6 {
                    break;
                }
                let d = to - at;
                walk(g, (-d.x).atan2(-d.y), 1);
            }
            let f = g.player.feet;
            assert!(Vec2::new(f.x, f.z).distance(to) < 0.6, "stuck at {f} on the way to {to}");
        }
    }

    #[test]
    fn every_room_can_be_walked_to_and_back() {
        let mut g = Game::new(Start::Sandbox(1));
        let room = |g: &Game| room::room_at(g.player.feet + Vec3::Y).map(|i| room::campus().rooms[i].area.id);
        assert_eq!(room(&g), Some("garage"));
        let up = [(80.0, 24.0), (95.0, 24.0), (95.0, -3.4), (128.5, -3.4), (130.0, 8.0), (215.0, 39.0)];
        follow(&mut g, &up[..3]);
        assert_eq!(room(&g), Some("office-hall"));
        follow(&mut g, &up[3..]);
        assert_eq!((room(&g), g.player.feet.y), (Some("second-floor"), LEVEL_HEIGHT));
        follow(&mut g, &[(260.0, 39.4)]);
        assert_eq!((room(&g), g.player.feet.y), (Some("annex"), LEVEL_HEIGHT));
        // and down again, out to the yard, and into the data center
        let back: Vec<(f32, f32)> = up.iter().rev().copied().collect();
        follow(&mut g, &back[..4]);
        assert_eq!((room(&g), g.player.feet.y), (Some("office-hall"), 0.0));
        follow(&mut g, &[(95.0, 60.0), (156.0, 78.0), (156.0, 120.0), (99.4, 150.0), (99.4, 162.0)]);
        assert_eq!(room(&g), Some("data-center"));
    }

    /// In from the west gate, through the open front of the lobby, round the rope to the wall of clients and out.
    #[test]
    fn the_lobby_is_open_to_whoever_walks_by() {
        let mut g = Game::new(Start::Tutorial(1));
        g.player = Player::at(Vec3::new(-8.0, 0.0, 92.0), 0.0, 0.0);
        follow(&mut g, &[(18.0, 92.0), (18.0, 99.0), (18.0, 103.9), (18.0, 105.2), (13.0, 105.2), (18.0, 105.2)]);
        walk(&mut g, std::f32::consts::PI, 60);
        assert!(g.player.feet.z < 106.0, "walked through the wall: {}", g.player.feet);
        follow(&mut g, &[(18.0, 103.0), (13.0, 101.5)]);
        // its walls are of glass, not of air
        walk(&mut g, std::f32::consts::FRAC_PI_2, 120);
        assert!(g.player.feet.x > 11.0, "walked through the glass: {}", g.player.feet);
        follow(&mut g, &[(13.0, 101.5), (18.0, 100.0), (18.0, 92.0)]);
    }

    /// Across the avenue, through the employment agency, to its back room: shut until its job is ours.
    #[test]
    fn the_back_room_of_a_shop_is_walked_into_once_the_job_is_taken() {
        let way = [(-30.0, 92.0), (-39.0, 94.0), (-43.8, 98.6), (-45.4, 99.0), (-45.4, 102.0)];
        let room = |g: &Game| room::room_at(g.player.feet + Vec3::Y).map(|i| room::campus().rooms[i].area.id);
        let mut g = Game::new(Start::Agency);
        assert_eq!(room(&g), Some("agency"), "it starts there");
        g.player = Player::at(Vec3::new(-8.0, 0.0, 92.0), 0.0, 0.0);
        follow(&mut g, &way);
        assert_eq!(room(&g), None);
        follow(&mut g, &[(-45.4, 105.0), (-50.7, 105.6), (-50.7, 115.4), (-37.6, 115.4)]);
        assert_eq!(room(&g), Some("agency"));
        // nobody has hired us yet
        let mut g = Game::new(Start::Sandbox(1));
        g.player = Player::at(Vec3::new(-8.0, 0.0, 92.0), 0.0, 0.0);
        follow(&mut g, &way);
        walk(&mut g, std::f32::consts::PI, 60);
        assert!(g.player.feet.z < 103.5, "walked through the door: {}", g.player.feet);
    }

    /// The build tool in cells of a metre: a desk where the crosshair points, a belt from it, and both as small
    /// as the room they stand in.
    #[test]
    fn a_back_room_is_built_in_by_the_metre() {
        use autonation_client::place::{cell_at, cell_size};
        use autonation_client::scene;
        let mut g = Game::new(Start::Agency);
        let look_at = |g: &mut Game, x: i32, y: i32| {
            let to = corner(x, y) + Vec3::new(0.5, 0.0, 0.5);
            let from = Vec3::new(to.x, 0.0, to.z + 2.0);
            let eye = Player::at(from, 0.0, 0.0).eye().y;
            g.player = Player::at(from, 0.0, -(eye / 2.0).atan());
        };
        let (x, y) = (69, 47);
        look_at(&mut g, x, y);
        pick(&mut g, EntityType::Machine(MachineType::MatchingDesk));
        assert_eq!((g.target.anchor, g.target.blocked.clone()), (Some((x, y)), None));
        let holo = scene::hologram(&mut g).unwrap();
        assert_eq!((holo.cell, holo.centre), (1.0, corner(x, y) + Vec3::new(0.5, 0.0, 0.5)));
        click(&mut g);
        assert!(g.sim.entity_at(x, y, Layer::Building).is_some());
        // a press at one cell and a release at another
        pick(&mut g, EntityType::Belt);
        look_at(&mut g, x - 3, y + 1);
        click(&mut g);
        look_at(&mut g, x + 1, y + 1);
        click(&mut g);
        let belts: Vec<_> = scene::drawn(&g.sim).into_iter().filter(|d| matches!(d.key, scene::ModelKey::Belt(..))).collect();
        assert_eq!(belts.len(), 5, "{belts:?}");
        for b in &belts {
            assert_eq!((b.scale, cell_at(b.pos).map(|c| cell_size(c.0, c.1))), (0.25, Some(1.0)));
        }
        // the desk is as big as it looks: one walks up to it and no further
        g.player = Player::at(corner(x, y) + Vec3::new(0.5, 0.0, 2.5), 0.0, 0.0);
        for _ in 0..60 {
            let on = Input { dt: 1.0 / 60.0, pointer_locked: true, wish: Vec2::new(0.0, 1.0), ..Input::default() };
            g.frame(&on, &mut Memory::default());
        }
        let gap = g.player.feet.z - corner(x, y + 1).z;
        assert!((0.3..0.5).contains(&gap), "{gap} m from the desk");
    }

    #[test]
    fn nothing_is_aimed_at_through_the_walls_of_a_back_room() {
        let mut g = Game::new(Start::Agency);
        // from the avenue, looking west at it
        g.player = Player::at(Vec3::new(-33.0, 0.0, 111.0), std::f32::consts::FRAC_PI_2, -0.1);
        pick(&mut g, EntityType::Belt);
        assert_eq!(g.target.cell, None);
    }

    #[test]
    fn what_is_not_ours_is_shut() {
        let mut g = Game::new(Start::Tutorial(1));
        g.player = Player::at(Vec3::new(76.0, 0.0, 20.0), 0.0, 0.0);
        walk(&mut g, -std::f32::consts::FRAC_PI_2, 200);
        assert!(g.player.feet.x < room::campus().rooms[0].hi.x, "walked into the hall: {}", g.player.feet);
        // the south gate leads to the lawn, and the hall's south gate is shut too
        follow(&mut g, &[(47.0, 30.0), (47.0, 60.0), (156.0, 88.0)]);
        walk(&mut g, 0.0, 100);
        assert!(g.player.feet.z > room::campus().rooms[1].hi.z, "walked into the hall: {}", g.player.feet);
    }

    #[test]
    fn upstairs_the_build_tool_works_on_the_upper_floor() {
        let mut g = Game::new(Start::Sandbox(1));
        g.player = Player::at(corner(40, LEVEL_ROWS + 10) + Vec3::X * 2.0, 0.0, -0.35);
        pick(&mut g, EntityType::Machine(MachineType::Trash));
        let cell = g.target.anchor.expect("something is aimed at");
        assert!(cell.1 >= LEVEL_ROWS && g.target.blocked.is_none(), "{cell:?}: {:?}", g.target.blocked);
        click(&mut g);
        assert!(g.sim.entity_at(cell.0, cell.1, Layer::Building).is_some());
        // what stands there blocks the way there, and not under it
        let into = corner(cell.0, cell.1) + Vec3::new(2.0, 0.0, 2.0);
        g.player = Player::at(into.with_y(0.0), 0.0, 0.0);
        walk(&mut g, 0.0, 20);
        assert!(g.player.feet.z < into.z - 2.0, "held up downstairs by what is upstairs");
    }

    #[test]
    fn the_viewpoints_stand_somewhere_a_player_can() {
        for name in VIEWPOINTS.iter().filter(|v| !v.starts_with("map")) {
            let mut g = Game::new(Start::Sandbox(1));
            assert!(apply_viewpoint(&mut g, name));
            let f = g.player.feet;
            assert!(!room::blocked(Vec2::new(f.x, f.z), f.y, 0.2, Deeds::ALL), "{name} is inside something");
        }
    }
}

#[test]
fn a_jump_clears_a_metre_and_a_half() {
    use autonation_client::player::Player;
    use autonation_client::room::Deeds;
    let mut p = Player::at(Vec3::new(76.0, 0.0, 20.0), 0.0, 0.0);
    let floor = p.feet.y;
    let mut top = 0.0f32;
    for i in 0..120 {
        p.walk(1.0 / 60.0, Vec2::ZERO, false, i == 0, Deeds::ALL, |_, _| None);
        top = top.max(p.feet.y - floor);
    }
    assert!((1.35..1.6).contains(&top), "{top} m");
    assert!(p.grounded());
    // but nobody lands inside a desk
    let mut p = Player::at(Vec3::new(76.0, 0.0, 20.0), 0.0, 0.0);
    let ahead = autonation_client::place::cell_at(p.feet - Vec3::Z * CELL).unwrap();
    for _ in 0..240 {
        p.walk(1.0 / 60.0, Vec2::Y, true, true, Deeds::ALL, |x, y| ((x, y) == ahead).then_some(1.15));
    }
    assert_ne!(autonation_client::place::cell_at(p.feet.with_y(0.0)), Some(ahead));
    assert!(p.feet.z > 20.0 - CELL, "it came through");
}
