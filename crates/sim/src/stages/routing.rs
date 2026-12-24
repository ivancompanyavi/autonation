//! Splitters, mergers, smart splitters (`routes` in the BUILDINGS table). They hold one item at
//! a time: stage 3 takes it from a belt, stage 4 puts it on the next free one, so they keep up with
//! the fastest belt.

use crate::config::{BELT_TIERS, PortKind};
use crate::entities::has_filter;
use crate::grid::opposite;
use crate::layout::Layout;
use crate::ports::Port;
use crate::types::{Entity, Item, MachineEntity};
use crate::world::World;

/// Take an item from the belt at input port `port` (counted among the input ports), if there is
/// room and no other belt with an item ready is before it in turn.
pub fn accept_in_turn(
    w: &World,
    m: &mut MachineEntity,
    item: &Item,
    port: usize,
    layout: &Layout,
) -> bool {
    if !m.output.is_empty() {
        return false;
    }
    let inputs: Vec<&Port> = layout
        .ports(m.id)
        .iter()
        .filter(|p| p.kind == PortKind::In)
        .collect();
    let n = inputs.len();
    let first = m.turn.unwrap_or(0);
    let next = (0..n)
        .map(|i| (first + i) % n)
        .find(|&i| i == port || item_ready(w, inputs[i], layout));
    if next != Some(port) {
        return false;
    }
    if n > 1 {
        m.turn = Some((port + 1) % n);
    }
    m.output.push(item.clone());
    true
}

/// A belt points into `port` and its item has reached the end.
fn item_ready(w: &World, port: &Port, layout: &Layout) -> bool {
    if !w.in_bounds(port.ox, port.oy) {
        return false;
    }
    let id = layout.building[w.cell(port.ox, port.oy)];
    matches!(w.state.entities.get(&id), Some(Entity::Belt(b))
        if b.dir == opposite(port.side)
            && b.item.is_some()
            && b.progress >= BELT_TIERS[b.tier].ticks_per_cell.unwrap())
}

/// The kind of port the next finished item leaves by: a smart splitter's chosen kind has its
/// own, and waits for it.
pub fn out_port(m: &MachineEntity, output: &[Item]) -> PortKind {
    let chosen = |i: &Item| has_filter(m.ty) && m.filter == Some(i.kind);
    if output.first().is_some_and(chosen) {
        PortKind::Filter
    } else {
        PortKind::Out
    }
}

/// Every belt at an output port is backed up (or there is none): its item reached the end and can't go
/// on. An item merely on its way over that belt doesn't count, or a full belt would leak.
pub fn out_is_stuck(w: &World, m: &MachineEntity, layout: &Layout) -> bool {
    layout.ports(m.id).iter().filter(|p| p.kind == PortKind::Out && w.in_bounds(p.ox, p.oy)).all(|p| {
        match w.state.entities.get(&layout.building[w.cell(p.ox, p.oy)]) {
            Some(Entity::Belt(b)) if b.dir != opposite(p.side) => {
                b.item.is_some() && b.progress >= BELT_TIERS[b.tier].ticks_per_cell.unwrap()
            }
            _ => true,
        }
    })
}
