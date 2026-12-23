//! Stage 4: agents, data mines and assemblers run their cycles and push items out of their ports.

use crate::config::{AgentRole, CAUTIOUS_NARRATION, DeveloperKind, PortKind, Treatment, building, developer, get_model};
use crate::entities::{
    cycle_ticks, has_inputs, has_overflow, is_extractor, slot_per_cycle, slot_takes, slots_of, team_size,
};
use crate::grid::opposite;
use crate::humans::{approver_catch_chance, end_shift, human_share_of, record_work, staff_cycle};
use crate::jobs::{check, place_person};
use crate::layout::Layout;
use crate::links::stage_links;
use crate::rng::next_random;
use crate::tutorial::narrate_once;
use crate::types::{Entity, Item, ItemKind, MachineEntity, MachineType, Mark, src};
use crate::upgrades::bug_storage;
use crate::world::{EventLevel, FlowDir, World};

use super::belts::ship;
use super::routing::{out_is_stuck, out_port};
use super::status::track_stalls;

/// What a cycle makes. Buildings with no special producer make one item of their output kind.
fn produce(w: &mut World, m: &mut MachineEntity, consumed: &[Item]) -> Vec<Item> {
    if building(m.ty).agent == Some(AgentRole::Coder) && refuses(w, m, consumed) {
        return vec![];
    }
    match m.ty {
        _ if building(m.ty).checks.is_some() => check(w, m, building(m.ty).checks.unwrap(), consumed[0].clone()),
        MachineType::MatchingDesk => place_person(w, consumed),
        _ if building(m.ty).treats.is_some() => consumed.iter().flat_map(|i| treat(w, building(m.ty).treats.unwrap(), i)).collect(),
        _ if building(m.ty).team.is_some() && building(m.ty).agent == Some(AgentRole::Coder) => {
            let mut made = vec![];
            for _ in 0..team_size(m.ty) as usize {
                let block = code_block(w, m.model.as_deref().expect("coders run a model"));
                record_work(&mut w.state, human_share_of(m));
                made.extend(with_docs(w, m, block));
            }
            made
        }
        MachineType::Coder => {
            let block = code_block(w, m.model.as_deref().expect("coders run a model"));
            record_work(&mut w.state, human_share_of(m));
            // A human approver sends a defective block back, if they look closely enough: the cycle is wasted.
            if block.defective
                && m.approver
                && next_random(&mut w.state) < approver_catch_chance(cycle_ticks(m, src(&w.state)))
            {
                w.state.stats.rejected += 1;
                return vec![];
            }
            with_docs(w, m, block)
        }
        MachineType::Reviewer => {
            let block = consumed[0].clone();
            let approver_catches = block.defective
                && m.approver
                && next_random(&mut w.state) < approver_catch_chance(cycle_ticks(m, src(&w.state)));
            if reviewer_rejects(m.model.as_deref().unwrap(), &block) || approver_catches {
                return reject(w, m, block);
            }
            vec![Item {
                validated: true,
                ..block
            }]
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
        MachineType::Office | MachineType::CopilotDesk => write_code(w, m, consumed),
        // A senior reviewer reads every line: every defective block is rejected, fake-green ones included.
        MachineType::SeniorDesk => {
            let block = consumed[0].clone();
            if block.defective {
                return reject(w, m, block);
            }
            vec![Item {
                validated: true,
                ..block
            }]
        }
        _ if building(m.ty).sells.is_some() => {
            let kind = building(m.ty).sells.unwrap();
            ship(w, kind);
            World::count(m, FlowDir::Out, kind.key(), 1);
            vec![]
        }
        _ => vec![w.new_item(building(m.ty).output.expect("producers have an output"))],
    }
}

/// A cautious model won't work with data nobody signed off: now and then it says no, and keeps the data.
fn refuses(w: &mut World, m: &MachineEntity, consumed: &[Item]) -> bool {
    let rate = get_model(m.model.as_deref().expect("coders run a model")).refusal_rate;
    let unsigned = || consumed.iter().any(|i| i.kind == ItemKind::Data && i.mark != Some(Mark::Signed));
    if rate == 0.0 || !unsigned() || next_random(&mut w.state) >= rate {
        return false;
    }
    *w.state.stats.refusals.get_or_insert(0) += 1;
    narrate_once(w, "cautious", |w| w.narrate(CAUTIOUS_NARRATION, EventLevel::Info));
    true
}

/// What the agent that makes up for a quirk hands on for one item.
fn treat(w: &mut World, how: Treatment, item: &Item) -> Vec<Item> {
    let mut item = item.clone();
    match (how, item.mark) {
        (Treatment::Finish, Some(Mark::Todo)) => {
            item.mark = None;
            item.defective = false;
        }
        (Treatment::Sign, _) => item.mark = Some(Mark::Signed),
        (Treatment::Simplify, Some(Mark::Overbuilt)) => {
            item.mark = None;
            let inside = item.model.as_deref().map_or(1.0, |m| get_model(m).blocks_inside).max(1.0);
            let mut blocks = vec![item.clone()];
            while (blocks.len() as f64) < inside {
                let id = w.new_item(item.kind).id;
                blocks.push(Item { id, ..item.clone() });
            }
            return blocks;
        }
        _ => {}
    }
    vec![item]
}

/// A code block, and the docs a verbose model writes with it.
fn with_docs(w: &mut World, m: &MachineEntity, block: Item) -> Vec<Item> {
    let docs = get_model(m.model.as_deref().expect("coders run a model")).docs_per_block;
    let mut made = vec![block];
    let mut i = 0.0;
    while i < docs {
        made.push(w.new_item(ItemKind::Docs));
        i += 1.0;
    }
    made
}

fn reject(w: &mut World, m: &mut MachineEntity, block: Item) -> Vec<Item> {
    w.state.stats.rejected += 1;
    m.rejects.push(block);
    vec![]
}

/// An office spends one developer and one user story: the developer writes code blocks by their
/// level, and each block may also make a bug, which leaves by the bug port.
fn write_code(w: &mut World, m: &mut MachineEntity, consumed: &[Item]) -> Vec<Item> {
    let dev = consumed
        .iter()
        .find_map(|i| DeveloperKind::of(i.kind))
        .unwrap_or(DeveloperKind::Junior);
    let level = developer(dev);
    let n = level.blocks
        * building(m.ty)
            .writes_code
            .map(|c| c.blocks_factor)
            .unwrap_or(1.0);
    let mut blocks = vec![];
    let mut i = 0.0;
    while i < n {
        blocks.push(w.new_item(ItemKind::Code));
        record_work(&mut w.state, human_share_of(m));
        if next_random(&mut w.state) < level.bug_rate {
            let bug = w.new_item(ItemKind::Bug);
            m.bugs.get_or_insert_with(Vec::new).push(bug);
        }
        i += 1.0;
    }
    blocks
}

/// An eval bench tests each block with tests its author never saw: a defective one is rejected, and a
/// fake-green one stops looking good. It writes a report when it has tested enough blocks; with nowhere
/// to put it, it keeps testing and the report waits.
fn test_code(w: &mut World, m: &mut MachineEntity, consumed: &[Item]) -> Vec<Item> {
    let def = building(m.ty);
    let per_report = def.tests_code.expect("eval benches test code");
    let mut block = consumed[0].clone();
    if block.defective {
        block.fake_green = false;
        reject(w, m, block);
    } else {
        m.passed.get_or_insert_with(Vec::new).push(block);
    }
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
        let ty = w.state.machine(id).unwrap().ty;
        let def = building(ty);
        // Extractors already ran in stage 1.
        if (def.output.is_none() && def.labels_training.is_none() && def.sells.is_none()) || is_extractor(ty) {
            continue;
        }
        // Labellers rank answers for a model in training: with no training run they wait.
        if def.labels_training.is_some() && w.state.training.is_none() {
            continue;
        }
        if !model_ready(w, ty) {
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
            if has_overflow(m.ty) && !out.is_empty() && out_is_stuck(w, m, layout) {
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
            if m.bugs.as_ref().is_some_and(|b| !b.is_empty()) {
                let mut bugs = m.bugs.take().unwrap();
                push_out(w, m, &mut bugs, PortKind::Bug, layout, Some("bug"));
                m.bugs = Some(bugs);
            }
        });
    }
    track_stalls(w, layout);
}

fn nothing_to_push(m: &MachineEntity) -> bool {
    let empty = |items: &Option<Vec<Item>>| items.as_ref().is_none_or(Vec::is_empty);
    m.output.is_empty() && m.rejects.is_empty() && empty(&m.passed) && empty(&m.bugs)
}

pub fn code_block(w: &mut World, model: &str) -> Item {
    let def = get_model(model);
    let r = next_random(&mut w.state);
    let defective = r < def.defect_rate + def.fake_green_rate;
    let fake_green = defective && r >= def.defect_rate;
    // a lazy model stops half way through a good one: it says so in a comment
    let todo = !defective && def.todo_rate > 0.0 && next_random(&mut w.state) < def.todo_rate;
    if defective {
        w.state.stats.defective_produced += 1;
    }
    if fake_green {
        w.state.stats.fake_green_produced += 1;
    }
    let mut item = w.new_item(ItemKind::Code);
    item.model = Some(model.to_string());
    item.defective = defective || todo;
    item.mark = if todo {
        Some(Mark::Todo)
    } else {
        (def.blocks_inside > 0.0).then_some(Mark::Overbuilt)
    };
    item.fake_green = fake_green;
    item
}

/// A reviewer rejects every normal defective block. It rejects a fake-green block only when its
/// model differs from the model of the coder that made it.
pub fn reviewer_rejects(reviewer_model: &str, block: &Item) -> bool {
    if !block.defective {
        return false;
    }
    if !block.fake_green {
        return true;
    }
    block.model.as_deref() != Some(reviewer_model)
}

/// Whether the model a machine works with, if it needs one, is trained.
pub fn model_ready(w: &World, ty: MachineType) -> bool {
    building(ty).requires_model.is_none_or(|m| w.state.model_unlocked(m))
}

/// Whether a machine has room to store what its next cycle makes (Satisfactory-style output storage).
pub fn has_room(w: &World, m: &MachineEntity) -> bool {
    if building(m.ty).tests_code.is_some() {
        // reports never hold up the code
        return m.rejects.is_empty() && m.passed.as_ref().is_none_or(Vec::is_empty);
    }
    if m.output.len() >= building(m.ty).storage.unwrap_or(1) || !m.rejects.is_empty() {
        return false;
    }
    (m.bugs.as_ref().map_or(0, Vec::len) as f64) < bug_storage(&w.state)
}

/// Generic cycle: start when every input slot has what a cycle needs, someone is at work (crewed
/// buildings) and there is room for the output; progress by `speed` per tick, produce when
/// progress reaches the cycle length.
pub fn advance_cycle(
    w: &mut World,
    m: &mut MachineEntity,
    speed: f64,
    produce: impl FnOnce(&mut World, &mut MachineEntity, &[Item]) -> Vec<Item>,
) {
    if !m.running {
        if !has_inputs(m) || !has_room(w, m) || !staff_cycle(m) {
            return;
        }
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
        end_shift(m);
    }
}

/// Take one cycle's worth of every input slot out of the buffer, oldest first.
fn take_inputs(m: &mut MachineEntity) -> Vec<Item> {
    let mut taken = vec![];
    for slot in slots_of(m.ty) {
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
        World::count(m, FlowDir::Out, &flow_key, 1);
        m.rr = (m.rr + i + 1) % n;
        break;
    }
}
