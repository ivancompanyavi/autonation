//! Everything derived from where things are: rebuilt when the layout changes, never saved.

use std::collections::HashMap;

use crate::areas::{Ground, ground, refusal};
use crate::config::{ConnectionType, LEVEL_ROWS, building, line_tiers};
use crate::entities::size_of;
use crate::grid::{DX, DY};
use crate::links::joined_cells;
use crate::ports::{Port, ports_of};
use crate::types::{Entity, EntityType, GameState, Layer, LineType};

#[derive(Clone, Debug, Default)]
pub struct NetDef {
    pub lines: Vec<u32>,
    pub machines: Vec<u32>,
    /// risers and trunk lines it runs through (one end of each)
    pub links: Vec<u32>,
    pub capacity: f64,
}

#[derive(Clone, Debug)]
pub struct Layout {
    pub width: i32,
    pub height: i32,
    /// cell index -> entity id per layer (0 = empty)
    pub building: Vec<u32>,
    pub power_line: Vec<u32>,
    pub compute_line: Vec<u32>,
    /// cell index -> what the campus allows there
    pub ground: Vec<Ground>,
    /// belt and machine ids, in id order
    pub belts: Vec<u32>,
    pub machines: Vec<u32>,
    /// per line kind (index = LineType as usize)
    pub networks: [Vec<NetDef>; 2],
    /// cell index -> network index per line kind (-1 = none)
    pub net_of_cell: [Vec<i32>; 2],
    /// machine id -> network index per line kind
    pub net_of_machine: [HashMap<u32, usize>; 2],
    /// machine id -> its ports in world coordinates
    pub ports: HashMap<u32, Vec<Port>>,
    /// agent id -> the managers it is in reach of
    pub managers: HashMap<u32, Vec<u32>>,
}

impl Layout {
    pub fn layer(&self, layer: Layer) -> &[u32] {
        match layer {
            Layer::Building => &self.building,
            Layer::PowerLine => &self.power_line,
            Layer::ComputeLine => &self.compute_line,
        }
    }
    fn layer_mut(&mut self, layer: Layer) -> &mut Vec<u32> {
        match layer {
            Layer::Building => &mut self.building,
            Layer::PowerLine => &mut self.power_line,
            Layer::ComputeLine => &mut self.compute_line,
        }
    }
    pub fn cell(&self, x: i32, y: i32) -> usize {
        (y * self.width + x) as usize
    }
    pub fn in_bounds(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && x < self.width && y < self.height
    }
    /// The id on (x, y) in `layer`, or 0.
    pub fn at(&self, layer: Layer, x: i32, y: i32) -> u32 {
        if !self.in_bounds(x, y) {
            return 0;
        }
        self.layer(layer)[self.cell(x, y)]
    }
    /// Why the campus doesn't let `ty` have the cell (x, y), whatever stands there now, if it doesn't.
    pub fn refusal(&self, ty: EntityType, x: i32, y: i32) -> Option<&'static str> {
        if !self.in_bounds(x, y) {
            return Some("Outside the map");
        }
        refusal(self.ground[self.cell(x, y)], ty, x, y)
    }
    pub fn ports(&self, machine: u32) -> &[Port] {
        self.ports.get(&machine).map(Vec::as_slice).unwrap_or(&[])
    }
}

/// Index the grid and find the line networks. A pure function of the state.
pub fn build_layout(state: &GameState) -> Layout {
    let (width, height) = (state.width, state.height);
    let n = (width * height).max(0) as usize;
    let mut layout = Layout {
        width,
        height,
        building: vec![0; n],
        power_line: vec![0; n],
        compute_line: vec![0; n],
        ground: ground(state),
        belts: vec![],
        machines: vec![],
        networks: [vec![], vec![]],
        net_of_cell: [vec![-1; n], vec![-1; n]],
        net_of_machine: [HashMap::new(), HashMap::new()],
        ports: HashMap::new(),
        managers: HashMap::new(),
    };
    for (&id, e) in &state.entities {
        let size = size_of(e.ty());
        let layer = Layer::of(e.ty());
        for dy in 0..size {
            for dx in 0..size {
                let (x, y) = (e.x() + dx, e.y() + dy);
                if layout.in_bounds(x, y) {
                    let c = layout.cell(x, y);
                    layout.layer_mut(layer)[c] = id;
                }
            }
        }
        match e {
            Entity::Belt(_) => layout.belts.push(id),
            Entity::Machine(m) => {
                layout.machines.push(id);
                layout.ports.insert(id, ports_of(m.ty, m.x, m.y, m.dir));
            }
            Entity::Line(_) => {}
        }
    }
    for kind in LineType::ALL {
        build_networks(state, &mut layout, kind);
    }
    find_managers(state, &mut layout);
    layout
}

/// Whether two footprints on the same floor are at most `reach` cells apart, corners included.
pub fn in_reach((ax, ay, asize): (i32, i32, i32), (bx, by, bsize): (i32, i32, i32), reach: i32) -> bool {
    let gap = |a: i32, asize: i32, b: i32, bsize: i32| (b - (a + asize)).max(a - (b + bsize)) + 1;
    ay.div_euclid(LEVEL_ROWS) == by.div_euclid(LEVEL_ROWS) && gap(ax, asize, bx, bsize) <= reach && gap(ay, asize, by, bsize) <= reach
}

fn find_managers(state: &GameState, layout: &mut Layout) {
    let machines: Vec<_> = layout.machines.iter().map(|id| state.machine(*id).unwrap()).collect();
    for boss in &machines {
        let Some(manages) = building(boss.ty).manages else { continue };
        for m in machines.iter().filter(|m| building(m.ty).agent.is_some()) {
            if in_reach((boss.x, boss.y, size_of(boss.ty.into())), (m.x, m.y, size_of(m.ty.into())), manages.reach) {
                layout.managers.entry(m.id).or_default().push(boss.id);
            }
        }
    }
}

fn build_networks(state: &GameState, layout: &mut Layout, kind: LineType) {
    let (width, height) = (layout.width, layout.height);
    let k = kind as usize;
    let lines = layout.layer(kind.into()).to_vec();
    let tiers = line_tiers(kind);
    // risers and trunk lines join cells that don't touch
    let joins = joined_cells(state, layout, ConnectionType::of(kind.into()).unwrap());
    let mut joins_at: HashMap<usize, Vec<usize>> = HashMap::new();
    for (j, (_, cells, _)) in joins.iter().enumerate() {
        for &c in cells {
            joins_at.entry(c).or_default().push(j);
        }
    }
    for c in 0..lines.len() {
        if lines[c] == 0 || layout.net_of_cell[k][c] >= 0 {
            continue;
        }
        let index = layout.networks[k].len();
        let mut net = NetDef {
            lines: vec![],
            machines: vec![],
            links: vec![],
            capacity: f64::INFINITY,
        };
        let mut stack = vec![c];
        layout.net_of_cell[k][c] = index as i32;
        while let Some(cur) = stack.pop() {
            let line = state
                .entities
                .get(&lines[cur])
                .and_then(Entity::as_line)
                .expect("a line on a line layer");
            net.lines.push(line.id);
            net.capacity = net.capacity.min(tiers[line.tier].capacity);
            for &j in joins_at.get(&cur).map(Vec::as_slice).unwrap_or(&[]) {
                let (id, cells, capacity) = &joins[j];
                if !net.links.contains(id) {
                    net.links.push(*id);
                    net.capacity = net.capacity.min(*capacity);
                }
                for &nc in cells {
                    if layout.net_of_cell[k][nc] < 0 {
                        layout.net_of_cell[k][nc] = index as i32;
                        stack.push(nc);
                    }
                }
            }
            let x = cur as i32 % width;
            let y = cur as i32 / width;
            for d in 0..4 {
                let (nx, ny) = (x + DX[d], y + DY[d]);
                if nx < 0 || ny < 0 || nx >= width || ny >= height {
                    continue;
                }
                let nc = (ny * width + nx) as usize;
                if lines[nc] != 0 && layout.net_of_cell[k][nc] < 0 {
                    layout.net_of_cell[k][nc] = index as i32;
                    stack.push(nc);
                }
            }
        }
        layout.networks[k].push(net);
    }
    // A machine joins the lowest-index network of a line on the outside cell of one of its ports of this kind.
    let port_kind = kind.port();
    for i in 0..layout.machines.len() {
        let m = layout.machines[i];
        let mut best: i32 = -1;
        for p in layout.ports(m) {
            if p.kind != port_kind || !layout.in_bounds(p.ox, p.oy) {
                continue;
            }
            let idx = layout.net_of_cell[k][layout.cell(p.ox, p.oy)];
            if idx >= 0 && (best < 0 || idx < best) {
                best = idx;
            }
        }
        if best >= 0 {
            layout.net_of_machine[k].insert(m, best as usize);
            layout.networks[k][best as usize].machines.push(m);
        }
    }
}
