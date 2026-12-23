//! Moving a selection, and auto-reconnecting the belts and lines that crossed its edge.

use std::collections::{HashMap, HashSet};

use crate::areas::Ground;
use crate::config::{ConnectionType, PortKind};
use crate::entities::size_of;
use crate::grid::{DX, DY, opposite};
use crate::jobs::{in_a_shop, is_fixture, job_at, room_changed};
use crate::links::{partner, peer_of};
use crate::ports::ports_of;
use crate::types::{ActionKind, BeltEntity, BeltTag, Dir, Entity, Layer, LineEntity, LineType};
use crate::upgrades::best_tier;
use crate::world::{EventLevel, World};

#[derive(Clone, Debug)]
pub struct BeltLink {
    /// the cell the source feeds after the move: the run starts here
    pub start: (i32, i32),
    /// the entity that should receive from the run's last belt
    pub target: u32,
}

#[derive(Clone, Debug)]
pub struct LineLink {
    pub kind: LineType,
    pub from: (i32, i32),
    pub to_cell: Option<(i32, i32)>,
    pub to_machine: Option<u32>,
}

/// Ids of every entity (buildings, belts, lines) with at least one cell in the rectangle, inclusive.
pub fn entities_in_rect(w: &World, x0: i32, y0: i32, x1: i32, y1: i32) -> Vec<u32> {
    let (ax, bx) = (x0.min(x1), x0.max(x1));
    let (ay, by) = (y0.min(y1), y0.max(y1));
    w.state
        .entities
        .values()
        .filter(|e| {
            let size = size_of(e.ty());
            e.x() <= bx && e.x() + size - 1 >= ax && e.y() <= by && e.y() + size - 1 >= ay
        })
        .map(Entity::id)
        .collect()
}

/// The same, plus the other end of every link among them: a link moves with both ends.
fn moved_with(w: &World, mut ids: Vec<u32>) -> Vec<u32> {
    let peers: Vec<u32> = ids.iter().filter_map(|&id| peer_of(w, id)).filter(|p| !ids.contains(p)).collect();
    ids.extend(peers);
    ids
}

/// Whether the entities in the rectangle can shift by (dx, dy): in bounds, and only onto free cells or their own.
pub fn can_move(w: &mut World, x0: i32, y0: i32, x1: i32, y1: i32, dx: i32, dy: i32) -> bool {
    let ids = moved_with(w, entities_in_rect(w, x0, y0, x1, y1));
    if ids.is_empty() {
        return false;
    }
    let moving: HashSet<u32> = ids.iter().copied().collect();
    let layout = w.layout();
    for id in &ids {
        let e = &w.state.entities[id];
        let size = size_of(e.ty());
        let layer = Layer::of(e.ty());
        // what came with a shop's room stays, and nothing goes from one place to another
        let site = |x: i32, y: i32| job_at(x, y).filter(|_| w.state.campus).map(|j| j.id);
        if is_fixture(e) || site(e.x(), e.y()) != site(e.x() + dx, e.y() + dy) {
            return false;
        }
        // a link must still face its other end
        if let Entity::Machine(m) = e
            && let Some(other) = m.peer.and_then(|p| w.state.entities.get(&p))
            && !partner(m.ty, m.x + dx, m.y + dy).is_ok_and(|p| (p.x, p.y) == (other.x() + dx, other.y() + dy))
        {
            return false;
        }
        for oy in 0..size {
            for ox in 0..size {
                let (x, y) = (e.x() + ox + dx, e.y() + oy + dy);
                if layout.refusal(e.ty(), x, y).is_some() {
                    return false;
                }
                let occupant = layout.layer(layer)[w.cell(x, y)];
                if occupant != 0 && !moving.contains(&occupant) {
                    return false;
                }
            }
        }
    }
    true
}

pub fn do_move(w: &mut World, a: &ActionKind) {
    let ActionKind::Move {
        x0,
        y0,
        x1,
        y1,
        dx,
        dy,
        reconnect,
    } = *a
    else {
        return;
    };
    if dx == 0 && dy == 0 {
        return;
    }
    if !can_move(w, x0, y0, x1, y1, dx, dy) {
        return w.warn("Can't move there: it's blocked or off the map.");
    }
    let ids = moved_with(w, entities_in_rect(w, x0, y0, x1, y1));
    let reconnect = reconnect.unwrap_or(true);
    let belt_links = if reconnect {
        broken_belt_links(w, &ids, dx, dy)
    } else {
        vec![]
    };
    let line_links = if reconnect {
        broken_line_links(w, &ids, dx, dy)
    } else {
        vec![]
    };

    // Items on belts and in machine buffers travel with their entity.
    for id in &ids {
        let e = w.state.entities.get_mut(id).unwrap();
        e.set_pos(e.x() + dx, e.y() + dy);
    }
    if let Some(t) = w.state.training.as_mut() {
        let in_rect =
            t.x >= x0.min(x1) && t.x <= x0.max(x1) && t.y >= y0.min(y1) && t.y <= y0.max(y1);
        // Keep the training run pointed at its network if the marked cell moved.
        if in_rect {
            t.x += dx;
            t.y += dy;
        }
    }
    w.invalidate();
    room_changed(w, x0 + dx, y0 + dy);

    let (mut belts, mut lines, mut failed) = (0, 0, 0);
    for link in &belt_links {
        let n = lay_belt_path(w, link);
        if n < 0 {
            failed += 1;
        } else {
            belts += n;
        }
    }
    for link in &line_links {
        let n = lay_line_path(w, link);
        if n < 0 {
            failed += 1;
        } else {
            lines += n;
        }
    }
    if belts != 0 || lines != 0 {
        w.emit(
            EventLevel::Info,
            format!("Reconnected: laid {belts} belt(s) and {lines} line cell(s)."),
        );
    }
    if failed != 0 {
        w.warn(format!(
            "Couldn't reconnect {failed} connection(s): no free path. Reconnect them by hand."
        ));
    }
}

/// Belt connections that cross the edge of the moved set. Each becomes a belt run to lay after the
/// move, from `start` (the cell the source now feeds) to any cell that feeds `target` correctly.
pub fn broken_belt_links(w: &mut World, ids: &[u32], dx: i32, dy: i32) -> Vec<BeltLink> {
    let moving: HashSet<u32> = ids.iter().copied().collect();
    let layout = w.layout();
    let mut links = vec![];
    let at = |x: i32, y: i32| layout.at(Layer::Building, x, y);
    for bid in &layout.belts {
        let b = w.state.belt(*bid).unwrap();
        let (tx, ty) = (b.x + DX[b.dir as usize], b.y + DY[b.dir as usize]);
        let tid = at(tx, ty);
        if tid == 0 {
            continue;
        }
        if let Entity::Belt(t) = &w.state.entities[&tid] {
            if t.dir == opposite(b.dir) {
                continue;
            }
        }
        if !moving.contains(bid) && moving.contains(&tid) {
            // An outside belt fed something that moved: run from where it points to the target's new side.
            links.push(BeltLink {
                start: (tx, ty),
                target: tid,
            });
        } else if moving.contains(bid) && !moving.contains(&tid) {
            // A moved belt fed something that stayed: run from where it now points back to its old cell.
            links.push(BeltLink {
                start: (tx + dx, ty + dy),
                target: tid,
            });
        }
    }
    for mid in &layout.machines {
        if !moving.contains(mid) {
            continue;
        }
        for p in layout.ports(*mid) {
            if !p.kind.gives_items() {
                continue;
            }
            let id = at(p.ox, p.oy);
            let Some(Entity::Belt(b)) = w.state.entities.get(&id) else {
                continue;
            };
            if moving.contains(&id) || b.dir == opposite(p.side) {
                continue;
            }
            // A moved machine output onto a belt that stayed: run from the port's new outside cell back to that belt.
            links.push(BeltLink {
                start: (p.ox + dx, p.oy + dy),
                target: id,
            });
        }
    }
    links
}

/// Line connections that cross the edge: an outside line cell that must reach a moved line cell or machine.
pub fn broken_line_links(w: &mut World, ids: &[u32], dx: i32, dy: i32) -> Vec<LineLink> {
    let moving: HashSet<u32> = ids.iter().copied().collect();
    let layout = w.layout();
    let mut links = vec![];
    for kind in LineType::ALL {
        let mut seen = HashSet::new();
        for id in ids {
            let e = &w.state.entities[id];
            if e.ty() != kind.into() {
                continue;
            }
            for d in 0..4 {
                let (nx, ny) = (e.x() + DX[d], e.y() + DY[d]);
                if !w.in_bounds(nx, ny) {
                    continue;
                }
                let nid = layout.layer(kind.into())[w.cell(nx, ny)];
                if nid == 0 || moving.contains(&nid) {
                    continue;
                }
                if !seen.insert((nx, ny)) {
                    continue;
                }
                links.push(LineLink {
                    kind,
                    from: (nx, ny),
                    to_cell: Some((e.x() + dx, e.y() + dy)),
                    to_machine: None,
                });
            }
        }
        // Machines that moved away from a line that stayed.
        for mid in &layout.machines {
            if !moving.contains(mid) {
                continue;
            }
            let mut from = None;
            for p in layout.ports(*mid) {
                if from.is_some() || p.kind != kind.port() || !w.in_bounds(p.ox, p.oy) {
                    continue;
                }
                let lid = layout.layer(kind.into())[w.cell(p.ox, p.oy)];
                if lid != 0 && !moving.contains(&lid) {
                    from = Some((p.ox, p.oy));
                }
            }
            if let Some(from) = from {
                links.push(LineLink {
                    kind,
                    from,
                    to_cell: None,
                    to_machine: Some(*mid),
                });
            }
        }
    }
    links
}

/// Cells (with the direction their belt must face) from which a belt feeds entity `id` correctly.
pub fn feed_cells(w: &World, id: u32) -> Vec<(usize, Dir)> {
    let mut out = vec![];
    match &w.state.entities[&id] {
        Entity::Belt(b) => {
            for d in 0..4u8 {
                if d == opposite(b.dir) {
                    continue; // would be head-on
                }
                let (x, y) = (b.x - DX[d as usize], b.y - DY[d as usize]);
                if w.in_bounds(x, y) {
                    out.push((w.cell(x, y), d));
                }
            }
        }
        Entity::Line(_) => {}
        Entity::Machine(m) => {
            for p in ports_of(m.ty, m.x, m.y, m.dir) {
                if p.kind == PortKind::In && w.in_bounds(p.ox, p.oy) {
                    out.push((w.cell(p.ox, p.oy), opposite(p.side)));
                }
            }
        }
    }
    out
}

/// Lay a belt run for a broken link. Returns belts laid, or -1 if no path.
pub fn lay_belt_path(w: &mut World, link: &BeltLink) -> i32 {
    let layout = w.layout();
    let (sx, sy) = link.start;
    if !w.in_bounds(sx, sy) || !w.state.entities.contains_key(&link.target) {
        return -1;
    }
    let start_c = w.cell(sx, sy);
    let start_occ = layout.building[start_c];
    if start_occ == link.target {
        return 0; // still connected after the move
    }
    if start_occ != 0 {
        return -1;
    }

    // Cells a new belt must avoid: fed by some other belt, or outside a machine's output port.
    let width = w.state.width;
    let n = (width * w.state.height) as usize;
    let mut forbidden = vec![false; n];
    for bid in &layout.belts {
        let b = w.state.belt(*bid).unwrap();
        let (x, y) = (b.x + DX[b.dir as usize], b.y + DY[b.dir as usize]);
        if w.in_bounds(x, y) {
            forbidden[w.cell(x, y)] = true;
        }
    }
    for mid in &layout.machines {
        for p in layout.ports(*mid) {
            if p.kind.gives_items() && w.in_bounds(p.ox, p.oy) {
                forbidden[w.cell(p.ox, p.oy)] = true;
            }
        }
    }
    let built_on = |c: usize| layout.ground[c] != Ground::Closed;
    if !built_on(start_c) {
        return -1;
    }
    let free = |c: usize| c == start_c || (layout.building[c] == 0 && !forbidden[c] && built_on(c));
    let mut goal_dir: HashMap<usize, Dir> = HashMap::new();
    for (c, d) in feed_cells(w, link.target) {
        if free(c) {
            goal_dir.insert(c, d);
        }
    }
    if goal_dir.is_empty() {
        return -1;
    }

    let mut prev = vec![-2i64; n];
    prev[start_c] = -1;
    let mut queue = vec![start_c];
    let mut hit: i64 = if goal_dir.contains_key(&start_c) {
        start_c as i64
    } else {
        -1
    };
    let mut qi = 0;
    while qi < queue.len() && hit < 0 {
        let c = queue[qi];
        let (x, y) = (c as i32 % width, c as i32 / width);
        for d in 0..4 {
            let (nx, ny) = (x + DX[d], y + DY[d]);
            if !w.in_bounds(nx, ny) {
                continue;
            }
            let nc = w.cell(nx, ny);
            if prev[nc] != -2 || !free(nc) {
                continue;
            }
            prev[nc] = c as i64;
            if goal_dir.contains_key(&nc) {
                hit = nc as i64;
                break;
            }
            queue.push(nc);
        }
        qi += 1;
    }
    if hit < 0 {
        return -1;
    }
    let mut path = vec![];
    let mut c = hit;
    while c != -1 {
        path.push(c as usize);
        c = prev[c as usize];
    }
    path.reverse();
    let hit = hit as usize;
    for i in 0..path.len() {
        let c = path[i];
        let (x, y) = (c as i32 % width, c as i32 / width);
        let mut dir = goal_dir[&hit];
        if i < path.len() - 1 {
            let nxt = path[i + 1];
            let nx = nxt as i32 % width;
            dir = if nx > x {
                1
            } else if nx < x {
                3
            } else if nxt > c {
                2
            } else {
                0
            };
        }
        let id = w.state.next_id;
        w.state.next_id += 1;
        w.state.entities.insert(
            id,
            Entity::Belt(BeltEntity {
                id,
                ty: BeltTag::Belt,
                x,
                y,
                dir,
                paid: None,
                tier: if in_a_shop(&w.state, x, y) { 0 } else { best_tier(&w.state, ConnectionType::Belt) },
                item: None,
                progress: 0,
                passed: None,
                last_in: None,
            }),
        );
        w.invalidate();
    }
    path.len() as i32
}

/// Lay line cells so an outside line reaches a moved line cell or machine again. Returns cells laid, or -1.
pub fn lay_line_path(w: &mut World, link: &LineLink) -> i32 {
    let kind = link.kind;
    let k = kind as usize;
    let layout = w.layout();
    let width = w.state.width;
    let (fx, fy) = link.from;
    let from_c = w.cell(fx, fy);
    let from_net = layout.net_of_cell[k][from_c];
    if from_net < 0 {
        return -1;
    }
    // Goal cells, and whether we are already connected.
    let mut goal: Vec<usize> = vec![];
    if let Some((tx, ty)) = link.to_cell {
        if layout.net_of_cell[k][w.cell(tx, ty)] == from_net {
            return 0;
        }
        goal.push(w.cell(tx, ty));
    } else {
        let mid = link.to_machine.unwrap();
        if layout.net_of_machine[k].contains_key(&mid) {
            return 0; // still connected, or it joined another network of this kind
        }
        for p in layout.ports(mid) {
            if p.kind == kind.port() && layout.refusal(kind.into(), p.ox, p.oy).is_none() {
                let c = w.cell(p.ox, p.oy);
                if !goal.contains(&c) {
                    goal.push(c);
                }
            }
        }
    }
    if goal.is_empty() {
        return -1;
    }
    let target_net = if link.to_cell.is_some() {
        layout.net_of_cell[k][goal[0]]
    } else {
        -1
    };
    let line_layer = layout.layer(kind.into());
    // Avoid touching unrelated networks, so a reconnect never merges them.
    let touches_other = |x: i32, y: i32| {
        for d in -1..4i32 {
            let (nx, ny) = if d < 0 {
                (x, y)
            } else {
                (x + DX[d as usize], y + DY[d as usize])
            };
            if !w.in_bounds(nx, ny) {
                continue;
            }
            let net = layout.net_of_cell[k][w.cell(nx, ny)];
            if net >= 0 && net != from_net && net != target_net {
                return true;
            }
        }
        false
    };
    let n = (width * w.state.height) as usize;
    let mut prev = vec![-2i64; n];
    prev[from_c] = -1;
    let mut queue = vec![from_c];
    let mut hit: i64 = -1;
    let mut qi = 0;
    while qi < queue.len() && hit < 0 {
        let c = queue[qi];
        let (x, y) = (c as i32 % width, c as i32 / width);
        for d in 0..4 {
            let (nx, ny) = (x + DX[d], y + DY[d]);
            if !w.in_bounds(nx, ny) {
                continue;
            }
            let nc = w.cell(nx, ny);
            if prev[nc] != -2 {
                continue;
            }
            if goal.contains(&nc) {
                prev[nc] = c as i64;
                hit = nc as i64;
                break;
            }
            if line_layer[nc] != 0 || layout.ground[nc] == Ground::Closed || touches_other(nx, ny) {
                continue;
            }
            prev[nc] = c as i64;
            queue.push(nc);
        }
        qi += 1;
    }
    if hit < 0 {
        return -1;
    }
    let mut laid = 0;
    let mut c = hit as usize;
    while c != from_c {
        if line_layer[c] == 0 {
            let id = w.state.next_id;
            let x = c as i32 % width;
            let tier = if in_a_shop(&w.state, x, c as i32 / width) { 0 } else { best_tier(&w.state, ConnectionType::of(kind.into()).unwrap()) };
            w.state.entities.insert(
                id,
                Entity::Line(LineEntity {
                    id,
                    ty: kind,
                    x,
                    y: c as i32 / width,
                    dir: 1,
                    paid: None,
                    tier,
                }),
            );
            w.state.next_id += 1;
            laid += 1;
        }
        c = prev[c] as usize;
    }
    w.invalidate();
    laid
}
