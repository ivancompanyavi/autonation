//! Stage 3: belts move items, and deliver them to machines at their input ports.

use std::collections::HashSet;

use crate::company::value_shipment;
use crate::config::{BELT_TIERS, CLIENTS, DEMOS_SINCE, FAKE_GREEN_NARRATION, PortKind, REVIEWS_SINCE, Sink, TICKETS, VERBOSE_NARRATION, building, product};
use crate::entities::{accepts_kind, slot_capacity, slot_for, slot_per_cycle, slot_takes, story_parts, work};
use crate::grid::{DX, DY, opposite};
use crate::jobs::deliver;
use crate::layout::Layout;
use crate::links::board;
use crate::stages::routing::accept_in_turn;
use crate::tutorial::narrate_once;
use crate::types::{Entity, GameState, Item, ItemKind, MachineEntity, MachineType, Mark};
use crate::sprints::is_over;
use crate::stock::vest;
use crate::upgrades::ticket_factor;
use crate::world::{EventLevel, FlowDir, World};

pub fn stage_belts(w: &mut World, layout: &Layout) {
    for &id in &layout.machines {
        let m = w.state.machine_mut(id).unwrap();
        m.jammed = false;
    }
    for &id in &layout.belts {
        let b = w.state.belt_mut(id).unwrap();
        let tpc = BELT_TIERS[b.tier].ticks_per_cell.unwrap();
        if b.item.is_some() && b.progress < tpc {
            b.progress += 1;
        }
    }
    let mut visited = HashSet::new();
    for &id in &layout.belts {
        advance_belt(w, id, layout, &mut visited);
    }
}

/// The belts that run into this one.
fn feeders<'a>(w: &'a World, id: u32, layout: &'a Layout) -> impl Iterator<Item = u32> + 'a {
    let to = w.state.belt(id).unwrap();
    let (x, y, dir) = (to.x, to.y, to.dir);
    (0..4u8).filter(move |&d| d != dir).filter_map(move |side| {
        let (fx, fy) = (x + DX[side as usize], y + DY[side as usize]);
        let from = if w.in_bounds(fx, fy) { layout.building[w.cell(fx, fy)] } else { 0 };
        w.state.belt(from).filter(|b| b.dir == opposite(side)).map(|_| from)
    })
}

/// The building beside this belt that puts things on it, if one does, and whether it has something to put there
/// now. What only routes items decides by itself where each one goes, so it doesn't count.
fn loader(w: &World, id: u32, layout: &Layout) -> Option<bool> {
    let to = w.state.belt(id).unwrap();
    (0..4usize).filter(|&d| d != to.dir as usize).find_map(|side| {
        let (fx, fy) = (to.x + DX[side], to.y + DY[side]);
        let from = if w.in_bounds(fx, fy) { layout.building[w.cell(fx, fy)] } else { 0 };
        let m = w.state.machine(from).filter(|m| !work(m).routes)?;
        let port = layout.ports(from).iter().find(|p| p.kind.gives_items() && (p.ox, p.oy) == (to.x, to.y))?;
        let some = |items: &Option<Vec<Item>>| items.as_ref().is_some_and(|i| !i.is_empty());
        Some(match port.kind {
            PortKind::Reject => !m.rejects.is_empty(),
            PortKind::Bug => some(&m.bugs),
            PortKind::Pass => some(&m.passed),
            _ => !m.output.is_empty(),
        })
    })
}

/// It has an item that is ready to move on.
fn at_its_end(w: &World, id: u32) -> bool {
    let b = w.state.belt(id).unwrap();
    b.item.is_some() && b.progress >= BELT_TIERS[b.tier].ticks_per_cell.unwrap()
}

pub fn advance_belt(w: &mut World, id: u32, layout: &Layout, visited: &mut HashSet<u32>) {
    if !visited.insert(id) {
        return;
    }
    let b = w.state.belt(id).unwrap();
    if b.item.is_none() || b.progress < BELT_TIERS[b.tier].ticks_per_cell.unwrap() {
        return;
    }
    let (bx, by, bdir) = (b.x, b.y, b.dir);
    let (tx, ty) = (bx + DX[bdir as usize], by + DY[bdir as usize]);
    if !w.in_bounds(tx, ty) {
        return;
    }
    let tid = layout.building[w.cell(tx, ty)];
    if tid == 0 {
        return;
    }
    match w.state.entities.get(&tid) {
        Some(Entity::Belt(target)) => {
            if target.dir == opposite(bdir) {
                return; // head-on belts never pass items
            }
            if target.item.is_some() {
                advance_belt(w, tid, layout, visited);
            }
            if w.state.belt(tid).unwrap().item.is_some() {
                return;
            }
            // Where belts meet they take turns, as in a merger: whoever was let in last waits for the others,
            // and for a building that puts its own things on the same belt.
            let others: Vec<u32> = feeders(w, tid, layout).filter(|&o| o != id).collect();
            let loader = loader(w, tid, layout);
            let waiting = loader == Some(true) || others.iter().any(|&o| at_its_end(w, o));
            if w.state.belt(tid).unwrap().last_in == Some(bdir) && waiting {
                return;
            }
            w.state.belt_mut(tid).unwrap().last_in = (!others.is_empty() || loader.is_some()).then_some(bdir);
            let b = w.state.belt_mut(id).unwrap();
            let item = b.item.take();
            b.progress = 0;
            b.passed = Some(b.passed.unwrap_or(0) + 1);
            let target = w.state.belt_mut(tid).unwrap();
            target.item = item;
            target.progress = 0;
        }
        Some(Entity::Machine(_)) => {
            // Only a belt on the outside cell of an input port, pointing into it, delivers.
            let Some(port) = layout
                .ports(tid)
                .iter()
                .filter(|p| p.kind == PortKind::In)
                .position(|p| p.ox == bx && p.oy == by && bdir == opposite(p.side))
            else {
                return;
            };
            let mut item = w.state.belt_mut(id).unwrap().item.take().unwrap();
            let kind = item.kind;
            let taken = w
                .with_machine(tid, |w, m| {
                    if building(m.ty).link.is_some() {
                        board(m, &item)
                    } else if building(m.ty).routes {
                        accept_in_turn(w, m, &item, port, layout)
                    } else {
                        accept(w, m, &mut item)
                    }
                })
                .unwrap();
            let b = w.state.belt_mut(id).unwrap();
            if taken {
                b.progress = 0;
                b.passed = Some(b.passed.unwrap_or(0) + 1);
                let m = w.state.machine_mut(tid).unwrap();
                World::count(m, FlowDir::In, kind.key(), 1);
            } else {
                // Refused: it stays on the belt (with any flag the refusal set).
                b.item = Some(item);
            }
        }
        _ => {}
    }
}

/// A machine takes an item from a belt at one of its input ports, or refuses it (the belt then
/// waits: a jam). On success the item is moved into the machine (the caller's copy is stale).
pub fn accept(w: &mut World, m: &mut MachineEntity, item: &mut Item) -> bool {
    let def = work(m);
    if def.sink == Some(Sink::Destroy) && def.small {
        return true; // not the factory's rubbish
    }
    if def.sink == Some(Sink::Destroy) {
        w.state.stats.trashed += 1;
        w.state.stats.scrapped += (item.kind == ItemKind::Code) as u64;
        return true;
    }
    if !accepts_kind(def, item.kind) {
        if item.kind == ItemKind::Docs && !item.refused {
            item.refused = true;
            narrate_once(w, "verbose", |w| w.narrate(VERBOSE_NARRATION, EventLevel::Info));
        }
        return false;
    }
    if def.sink == Some(Sink::Deliver) {
        deliver(w, m, item);
        return true;
    }
    if wants_a_demo(w, m, item) {
        m.jammed = true;
        if !item.refused {
            item.refused = true;
            w.warn(format!("{} jammed on a feature its client hasn't seen. Since there are demo rooms, every feature goes through one first.", def.name));
        }
        return false;
    }
    if def.sink == Some(Sink::Ship) {
        ship(w, item.kind, item.misread);
        return true;
    }
    if def.refuses_defective && item.defective {
        // A product studio refuses defective blocks, fake-green ones included: the line jams.
        m.jammed = true;
        if !item.refused {
            item.refused = true;
            let what = if item.mark == Some(Mark::Todo) {
                "a half-finished code block. The rest says TODO. Clear the jam."
            } else if item.fake_green {
                "a block that passed review. Its tests seem to be... missing."
            } else {
                "a defective code block. Clear the jam."
            };
            w.warn(format!("{} jammed on {what}", def.name));
            if item.fake_green {
                narrate_once(w, "fake-green", |w| {
                    w.narrate(FAKE_GREEN_NARRATION, EventLevel::Info)
                });
            }
        }
        return false;
    }
    if needs_review(w, m, item) {
        // Once there are review rooms, they only take reviewed code: an unreviewed block jams it too.
        m.jammed = true;
        if !item.refused {
            item.refused = true;
            w.warn(format!("{} jammed on a code block nobody reviewed. Since agents write code, every block goes through one first.", def.name));
        }
        return false;
    }
    let slot = slot_for(def, item.kind).expect("an accepted kind has a slot");
    let held = m.input.iter().filter(|i| slot_takes(slot, i.kind)).count() as f64;
    // a story keeps a coder agent busy for several blocks: it goes in as that many parts
    let parts = story_parts(m, item.kind);
    // data left over from the last block, too little for another one, doesn't keep a story out
    let over = if parts > 1.0 { held % slot_per_cycle(m, slot).max(1.0) } else { 0.0 };
    if held + parts > slot_capacity(m, slot).max(parts + over) {
        return false;
    }
    for _ in 0..parts as usize {
        m.input.push(item.clone());
    }
    true
}

/// Code blocks must be reviewed first, once agents write code.
fn needs_review(w: &World, m: &MachineEntity, item: &Item) -> bool {
    work(m).wants_review && item.kind == ItemKind::Code && !item.validated && is_over(&w.state, REVIEWS_SINCE)
}

/// Its client must have accepted a feature before it is sold or built upon, once clients ask for that.
fn wants_a_demo(w: &World, m: &MachineEntity, item: &Item) -> bool {
    item.kind == ItemKind::Feature && !item.validated && m.ty != MachineType::DemoRoom && is_over(&w.state, DEMOS_SINCE)
}

/// A product leaves the company: count it and sell it. What the client didn't ask for earns less.
pub fn ship(w: &mut World, kind: ItemKind, misread: bool) {
    let kind = if kind == ItemKind::AcceptedFeature { ItemKind::Feature } else { kind };
    let share = if misread { CLIENTS.misread_worth } else { 1.0 };
    value_shipment(&mut w.state, kind, share);
    vest(w, share * product(kind).map_or(0.0, |p| p.value));
    w.state.stats.misread += misread as u64;
    bring_tickets(&mut w.state, kind);
    let s = &mut w.state.stats;
    s.shipped += 1;
    *s.products.entry(kind.key().to_string()).or_insert(0) += 1;
    for v in s.shipped_since.values_mut() {
        *v += 1;
    }
}

/// Whoever gets a delivery writes in sooner or later, once the company is big enough to be written to.
fn bring_tickets(st: &mut GameState, kind: ItemKind) {
    if st.campaign && !st.milestone_reached(TICKETS.from_milestone) {
        return;
    }
    let more = product(kind).map_or(0.0, |p| p.value) * TICKETS.per_feature * ticket_factor(st);
    st.tickets = (st.tickets + more).min(TICKETS.most);
}
