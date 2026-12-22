//! Link buildings: belt lifts, belt bridges, risers and trunk lines. They stand in pairs, one end in
//! each of two areas, and are the only way between floors and buildings. Which areas face each other is
//! data (ROUTES), so the spot of one end decides the spot of the other. A link carries less than the
//! belts or lines around it: a belt lift lets fewer items through, and a riser or trunk line caps its
//! whole network, like any segment of a lower tier.

use crate::areas::{area, area_at};
use crate::config::{ConnectionType, LEVEL_ROWS, LinkDef, LinkRoute, LinkTier, ROUTES, TICKS_PER_SECOND, building};
use crate::layout::Layout;
use crate::types::{Carried, Dir, EntityType, GameState, Item, Layer, MachineEntity, MachineType};
use crate::world::World;

pub fn link_of(ty: EntityType) -> Option<&'static LinkDef> {
    ty.machine().and_then(|m| building(m).link.as_ref())
}

pub fn link_tier(m: &MachineEntity) -> Option<&'static LinkTier> {
    building(m.ty).link.as_ref().and_then(|l| l.tiers.get(m.tier.unwrap_or(0)))
}

/// Ticks between two items through a belt lift or bridge.
pub fn interval(t: &LinkTier) -> u32 {
    (TICKS_PER_SECOND as f64 / t.capacity).round() as u32
}

/// Where the other end of a link stands.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Partner {
    pub x: i32,
    pub y: i32,
    pub route: LinkRoute,
    /// the way across, for links between buildings
    pub dir: Option<Dir>,
}

/// The spot of the other end of a link of type `ty` with one end at (x, y), or why it can't stand there.
pub fn partner(ty: MachineType, x: i32, y: i32) -> Result<Partner, &'static str> {
    let def = building(ty).link.as_ref().expect("only links have a partner");
    let Some(here) = area_at(x, y) else {
        return Err(def.place_hint);
    };
    let row = y - here.level * LEVEL_ROWS;
    for r in ROUTES.iter().filter(|r| def.routes.contains(&r.route)) {
        let other = match r.between {
            [a, b] if a == here.id => b,
            [a, b] if b == here.id => a,
            _ => continue,
        };
        let there = area(other).expect("routes join areas");
        if r.route == LinkRoute::Floors {
            let y = row + there.level * LEVEL_ROWS;
            if there.contains(x, y) {
                return Ok(Partner { x, y, route: r.route, dir: None });
            }
            continue;
        }
        // both ends at the walls that face each other, straight across
        let across = |at: i32, (lo, len): (i32, i32), (other_lo, other_len): (i32, i32)| {
            if lo + len <= other_lo && at == lo + len - 1 {
                Some((other_lo, true))
            } else if other_lo + other_len <= lo && at == lo {
                Some((other_lo + other_len - 1, false))
            } else {
                None
            }
        };
        let east_west = across(x, (here.x, here.width), (there.x, there.width));
        let south_north = across(row, (here.y, here.height), (there.y, there.height));
        let (px, prow, dir, along) = match (east_west, south_north) {
            (Some((px, east)), _) => (px, row, if east { 1 } else { 3 }, row - here.y),
            (_, Some((py, south))) => (x, py, if south { 2 } else { 0 }, x - here.x),
            _ => continue,
        };
        let py = prow + there.level * LEVEL_ROWS;
        if !there.contains(px, py) {
            continue;
        }
        if along >= r.walkway.0 && along < r.walkway.0 + r.walkway.1 {
            return Err("The walkway to the other building comes through here");
        }
        return Ok(Partner { x: px, y: py, route: r.route, dir: Some(dir) });
    }
    Err(def.place_hint)
}

/// A belt hands an item to the entrance of a lift or bridge: one every `interval` ticks.
pub fn board(m: &mut MachineEntity, item: &Item) -> bool {
    let tier = link_tier(m).expect("a belt link has a tier");
    let carrying = m.carrying.get_or_insert_with(Vec::new);
    if carrying.last().is_some_and(|c| c.left + interval(tier) > tier.travel_ticks) {
        return false;
    }
    carrying.push(Carried { item: item.clone(), left: tier.travel_ticks });
    true
}

/// Stage 4: everything on a lift or bridge moves on, and what arrived gets off if the exit is free.
/// Behind a full exit the items queue up, an interval apart, until no more can get on.
pub fn stage_links(w: &mut World, layout: &Layout) {
    for &id in &layout.machines {
        let Some(m) = w.state.machine_mut(id) else { continue };
        let (Some(peer), Some(tier)) = (m.peer, link_tier(m)) else { continue };
        let Some(carrying) = m.carrying.as_mut().filter(|c| !c.is_empty()) else { continue };
        let apart = interval(tier);
        for (i, c) in carrying.iter_mut().enumerate() {
            c.left = c.left.saturating_sub(1).max(c.left.min(i as u32 * apart));
        }
        if carrying[0].left > 0 {
            continue;
        }
        let exit_free = w.state.machine(peer).is_some_and(|p| p.output.is_empty());
        if exit_free {
            let arrived = w.state.machine_mut(id).unwrap().carrying.as_mut().unwrap().remove(0);
            w.state.machine_mut(peer).unwrap().output.push(arrived.item);
        }
    }
}

/// Links of `kind` with a line on both ends: the cells they join, and what they let through.
pub fn joined_cells(state: &GameState, layout: &Layout, kind: ConnectionType) -> Vec<(u32, Vec<usize>, f64)> {
    let mut joins = vec![];
    for &id in &layout.machines {
        let Some(m) = state.machine(id) else { continue };
        let Some(peer) = m.peer.filter(|p| *p > id) else { continue };
        let Some(tier) = link_tier(m).filter(|_| building(m.ty).link.as_ref().unwrap().carries == kind) else { continue };
        let layer = layout.layer(Layer::of(kind.entity_type()));
        let wired = |id: u32| -> Vec<usize> {
            let outside = layout.ports(id).iter().filter(|p| layout.in_bounds(p.ox, p.oy));
            outside.map(|p| layout.cell(p.ox, p.oy)).filter(|&c| layer[c] != 0).collect()
        };
        let (mut here, there) = (wired(id), wired(peer));
        if here.is_empty() || there.is_empty() {
            continue;
        }
        here.extend(there);
        joins.push((id, here, tier.capacity));
    }
    joins
}

/// The other end of the link `id` is one end of.
pub fn peer_of(w: &World, id: u32) -> Option<u32> {
    w.state.machine(id).and_then(|m| m.peer).filter(|p| w.state.entities.contains_key(p))
}
