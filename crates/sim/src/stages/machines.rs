//! Stage 4: agents, data mines and studios run their cycles and push items out of their ports.

use crate::company::renewal_value;
use crate::config::{AgentRole, AnswersDef, BuildingDef, PortKind, building};
use crate::entities::{
    cycle_ticks, has_inputs, has_overflow, is_extractor, planned, slot_per_cycle, slot_takes, slots_of, team_size, work,
};
use crate::grid::opposite;
use crate::jobs::{check, place_person};
use crate::layout::Layout;
use crate::links::stage_links;
use crate::sprints::work_key;
use crate::staff::{human_share_of, record_work, unstaffed};
use crate::types::{Entity, Item, ItemKind, MachineEntity, MachineType, src};
use crate::world::{FlowDir, World};

use super::belts::ship;
use super::routing::{out_is_stuck, out_port};
use super::status::track_stalls;

/// What a cycle makes. The same goes in and the same comes out, every time: there is no chance in the factory
/// (Ivan, 2026-12-24). Buildings with no special producer make one item of their output kind.
pub fn produce(w: &mut World, m: &mut MachineEntity, consumed: &[Item]) -> Vec<Item> {
    match m.ty {
        _ if building(m.ty).checks.is_some() => check(w, m, building(m.ty).checks.unwrap(), consumed[0].clone()),
        MachineType::MatchingDesk => place_person(w, consumed),
        // One agent, or a team of them.
        _ if building(m.ty).agent == Some(AgentRole::Coder) => (0..team_size(m.ty) as usize)
            .map(|_| {
                record_work(&mut w.state, human_share_of(m));
                let block = w.new_item(ItemKind::Code);
                Item { model: m.model.clone(), ..block }
            })
            .collect(),
        MachineType::SeniorDesk | MachineType::Reviewer => {
            w.state.stats.agents_reviewed += consumed.iter().filter(|b| b.model.is_some()).count() as u64;
            consumed.iter().map(|block| Item { validated: true, ..block.clone() }).collect()
        }
        // Preference data: each pair a human ranks pushes the training run forward.
        MachineType::LabelDesk => {
            let labels = building(m.ty).labels_training.unwrap_or(0.0);
            if let Some(t) = w.state.training.as_mut() {
                t.progress += labels;
            }
            w.state.stats.labelled = Some(w.state.stats.labelled.unwrap_or(0) + 1);
            vec![]
        }
        MachineType::EvalBench => test_code(w, m, consumed),
        _ if work(m).writes_code.is_some() => write_code(w, m, consumed),
        _ if work(m).points.is_some() => {
            w.state.points += work(m).points.unwrap();
            vec![]
        }
        _ if work(m).answers.is_some() => answer(w, work(m).answers.unwrap()),
        _ if work(m).sells.is_some() => {
            let kind = work(m).sells.unwrap();
            ship(w, kind);
            World::count(m, FlowDir::Out, kind.key(), 1);
            vec![]
        }
        _ => {
            let kind = work(m).output.expect("producers have an output");
            (0..work(m).batch.unwrap_or(1)).map(|_| w.new_item(kind)).collect()
        }
    }
}

/// A batch of tickets is answered: some customers renew, somebody has an idea.
fn answer(w: &mut World, how: AnswersDef) -> Vec<Item> {
    w.state.stats.answered += how.batch as u64;
    if w.state.campaign {
        w.state.company.cash += how.renewals * renewal_value(&w.state);
    }
    (0..how.requests).map(|_| w.new_item(ItemKind::Request)).collect()
}

/// An office turns stories into code blocks, more of them out of a story that was planned first.
fn write_code(w: &mut World, m: &MachineEntity, consumed: &[Item]) -> Vec<Item> {
    let how = work(m).writes_code.expect("offices write code");
    let each = how.blocks / consumed.len() as f64;
    let blocks: f64 = consumed.iter().map(|story| each * planned(story.kind)).sum();
    (0..(blocks + 1e-6) as usize)
        .map(|_| {
            record_work(&mut w.state, human_share_of(m));
            w.new_item(ItemKind::Code)
        })
        .collect()
}

/// An eval bench tests each block and hands it on. It writes a report when it has tested enough of them; with
/// nowhere to put it, it keeps testing and the report waits.
fn test_code(w: &mut World, m: &mut MachineEntity, consumed: &[Item]) -> Vec<Item> {
    let def = work(m);
    let per_report = def.tests_code.expect("eval benches test code");
    m.passed.get_or_insert_with(Vec::new).extend(consumed.iter().cloned());
    let tested = m.tested.unwrap_or(0.0) + 1.0;
    if tested >= per_report && m.output.len() < def.storage.unwrap_or(1) {
        m.tested = Some(0.0);
        return vec![w.new_item(def.output.expect("eval benches write reports"))];
    }
    m.tested = Some(tested.min(per_report));
    vec![]
}

pub fn stage_machines(w: &mut World, layout: &Layout) {
    for &id in &layout.machines {
        let def = work(w.state.machine(id).unwrap());
        // Extractors already ran in stage 1.
        if (def.output.is_none() && def.labels_training.is_none() && def.sells.is_none() && def.points.is_none()) || is_extractor(def) {
            continue;
        }
        // Labellers rank answers for a model in training: with no training run they wait.
        if def.labels_training.is_some() && w.state.training.is_none() {
            continue;
        }
        if !model_ready(w, def) {
            continue;
        }
        let speed = w.speed_of(id);
        w.with_machine(id, |w, m| advance_cycle(w, m, speed, produce));
    }
    stage_links(w, layout);
    for &id in &layout.machines {
        // taking a machine out of the world costs more than looking at it
        if w.state.machine(id).is_none_or(|m| nothing_to_push(m)) {
            continue;
        }
        w.with_machine(id, |w, m| {
            let mut out = std::mem::take(&mut m.output);
            let port = out_port(m, &out);
            push_out(w, m, &mut out, port, layout, None);
            if port == PortKind::Out && has_overflow(m.ty) && !out.is_empty() && out_is_stuck(w, m, layout) {
                push_out(w, m, &mut out, PortKind::Overflow, layout, None);
            }
            m.output = out;
            let mut rejects = std::mem::take(&mut m.rejects);
            push_out(w, m, &mut rejects, PortKind::Reject, layout, Some("reject"));
            m.rejects = rejects;
            if m.passed.as_ref().is_some_and(|p| !p.is_empty()) {
                let mut passed = m.passed.take().unwrap();
                push_out(w, m, &mut passed, PortKind::Pass, layout, None);
                m.passed = Some(passed);
            }
        });
    }
    track_stalls(w, layout);
}

fn nothing_to_push(m: &MachineEntity) -> bool {
    let empty = |items: &Option<Vec<Item>>| items.as_ref().is_none_or(Vec::is_empty);
    m.output.is_empty() && m.rejects.is_empty() && empty(&m.passed)
}

/// Whether the model a machine works with, if it needs one, is trained.
pub fn model_ready(w: &World, def: &BuildingDef) -> bool {
    def.requires_model.is_none_or(|m| w.state.model_unlocked(m))
}

/// Whether a machine has room to store what its next cycle makes (Satisfactory-style output storage).
pub fn has_room(m: &MachineEntity) -> bool {
    if work(m).tests_code.is_some() {
        // reports never hold up the code
        return m.passed.as_ref().is_none_or(Vec::is_empty);
    }
    m.output.len() < work(m).storage.unwrap_or(1) && m.rejects.is_empty()
}

/// Whether enough customers have written for somebody to answer them.
pub fn has_tickets(w: &World, def: &BuildingDef) -> bool {
    def.answers.is_none_or(|a| w.state.tickets >= a.batch)
}

/// Generic cycle: start when every input slot has what a cycle needs, somebody is at work (where people
/// work) and there is room for the output; progress by `speed` per tick, produce when
/// progress reaches the cycle length.
pub fn advance_cycle(
    w: &mut World,
    m: &mut MachineEntity,
    speed: f64,
    produce: impl FnOnce(&mut World, &mut MachineEntity, &[Item]) -> Vec<Item>,
) {
    if !m.running {
        if !has_inputs(m) || !has_room(m) || !has_tickets(w, work(m)) || unstaffed(m) {
            return;
        }
        w.state.tickets -= work(m).answers.map_or(0.0, |a| a.batch);
        m.working = take_inputs(m);
        m.running = true;
        m.progress = 0.0;
    }
    m.progress += speed;
    if m.progress >= cycle_ticks(m, src(&w.state)) {
        let working = std::mem::take(&mut m.working);
        let made = produce(w, m, &working);
        m.output.extend(made);
        m.running = false;
        m.progress = 0.0;
    }
}

/// Take one cycle's worth of every input slot out of the buffer, oldest first.
fn take_inputs(m: &mut MachineEntity) -> Vec<Item> {
    let mut taken = vec![];
    for slot in slots_of(work(m)) {
        let mut need = slot_per_cycle(m, slot);
        let mut i = 0;
        while i < m.input.len() && need > 0.0 {
            if slot_takes(slot, m.input[i].kind) {
                taken.push(m.input.remove(i));
                need -= 1.0;
            } else {
                i += 1;
            }
        }
    }
    taken
}

/// Move finished items onto empty belts at ports of `kind`, round-robin, never onto a belt pointing back in.
pub fn push_out(
    w: &mut World,
    m: &mut MachineEntity,
    items: &mut Vec<Item>,
    kind: PortKind,
    layout: &Layout,
    key: Option<&str>,
) {
    if items.is_empty() {
        return;
    }
    let mut belts: Vec<u32> = vec![];
    for p in layout.ports(m.id) {
        if p.kind != kind || !w.in_bounds(p.ox, p.oy) {
            continue;
        }
        let id = layout.building[w.cell(p.ox, p.oy)];
        if let Some(Entity::Belt(b)) = w.state.entities.get(&id) {
            if b.dir != opposite(p.side) {
                belts.push(id);
            }
        }
    }
    if belts.is_empty() {
        return;
    }
    let n = belts.len();
    for i in 0..n {
        if items.is_empty() {
            break;
        }
        let b = w.state.belt_mut(belts[(m.rr + i) % n]).unwrap();
        if b.item.is_some() {
            continue;
        }
        let item = items.remove(0);
        let flow_key = key
            .map(str::to_string)
            .unwrap_or_else(|| item.kind.key().to_string());
        b.item = Some(item);
        b.progress = 0;
        // its turn is over: a belt that runs into the same one goes next
        b.last_in = None;
        World::count(m, FlowDir::Out, &flow_key, 1);
        if key.is_none() {
            *w.state.stats.work.entry(work_key(m.ty, &flow_key)).or_insert(0) += 1;
        }
        m.rr = (m.rr + i + 1) % n;
        break;
    }
}
