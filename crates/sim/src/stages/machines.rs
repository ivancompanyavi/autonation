//! Stage 4: agents, data mines and studios run their cycles and push items out of their ports.

use crate::company::renewal_value;
use crate::config::{AgentRole, AnswersDef, BUGS, BuildingDef, CAUTIOUS_NARRATION, CLIENTS, PortKind, TICKETS, Treatment, building, get_model};
use crate::entities::{
    cycle_ticks, has_inputs, has_overflow, is_extractor, slot_per_cycle, slot_takes, slots_of, team_size, work,
};
use crate::grid::opposite;
use crate::jobs::{check, place_person};
use crate::layout::Layout;
use crate::links::stage_links;
use crate::rng::next_random;
use crate::sprints::work_key;
use crate::staff::{catch_chance, human_share_of, record_work, signed_off, unstaffed};
use crate::tutorial::narrate_once;
use crate::types::{Entity, Item, ItemKind, MachineEntity, MachineType, Mark, src};
use crate::upgrades::{bug_factor, docs_factor, misread_factor};
use crate::world::{EventLevel, FlowDir, World};

use super::belts::ship;
use super::routing::{out_is_stuck, out_port};
use super::status::track_stalls;

/// What a cycle makes. Buildings with no special producer make one item of their output kind.
pub fn produce(w: &mut World, m: &mut MachineEntity, consumed: &[Item]) -> Vec<Item> {
    if building(m.ty).agent == Some(AgentRole::Coder) && refuses(w, m, consumed) {
        return vec![];
    }
    match m.ty {
        _ if building(m.ty).checks.is_some() => check(w, m, building(m.ty).checks.unwrap(), consumed[0].clone()),
        MachineType::MatchingDesk => place_person(w, consumed),
        _ if work(m).treats.is_some() => consumed.iter().flat_map(|i| treat(w, work(m).treats.unwrap(), i)).collect(),
        _ if building(m.ty).team.is_some() && building(m.ty).agent == Some(AgentRole::Coder) => {
            let mut made = vec![];
            for _ in 0..team_size(m.ty) as usize {
                let block = agent_block(w, m, consumed);
                record_work(&mut w.state, human_share_of(m));
                made.extend(with_docs(w, m, block));
            }
            made
        }
        MachineType::Coder => {
            let block = agent_block(w, m, consumed);
            record_work(&mut w.state, human_share_of(m));
            // Whoever signs off sends a defective block back, if they look closely enough: the cycle is wasted.
            if block.defective && signed_off(m) && next_random(&mut w.state) < catch_chance(m, cycle_ticks(m, src(&w.state))) {
                w.state.stats.rejected += 1;
                return vec![];
            }
            with_docs(w, m, block)
        }
        MachineType::Reviewer => {
            let block = consumed[0].clone();
            let approver_catches = block.defective
                && signed_off(m)
                && next_random(&mut w.state) < catch_chance(m, cycle_ticks(m, src(&w.state)));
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
        _ if work(m).writes_code.is_some() => write_code(w, m, consumed),
        _ if work(m).points.is_some() => {
            w.state.points += work(m).points.unwrap();
            vec![]
        }
        _ if work(m).answers.is_some() => answer(w, m, work(m).answers.unwrap()),
        // Somebody fixes what a review sent back. Whether they did is for the next review to say.
        MachineType::Office if work(m).output == Some(ItemKind::Code) => {
            let block = w.new_item(ItemKind::Code);
            vec![Item { misread: consumed[0].misread, ..block }]
        }
        // What a client says, written down: quickly, some of it is what they said and not what they meant.
        _ if building(m.ty).recipes.iter().any(|r| r.work.misreads) => {
            let story = w.new_item(ItemKind::Story);
            let hard = !w.state.campaign || w.state.milestone_reached(CLIENTS.from_milestone);
            let chance = CLIENTS.misread * misread_factor(&w.state);
            let misread = work(m).misreads && hard && next_random(&mut w.state) < chance;
            let mut stories = vec![Item { misread, ..story }];
            for _ in 1..work(m).batch.unwrap_or(1) {
                let next = w.new_item(ItemKind::Story);
                stories.push(Item { misread, ..next });
            }
            stories
        }
        // An agent never gets it wrong, and has an idea of its own to go with it.
        MachineType::ProductAgent => {
            let asked = w.new_item(ItemKind::Story);
            let idea = w.new_item(ItemKind::Story);
            vec![asked, Item { misread: true, ..idea }]
        }
        // It draws the screen it always draws, which now and then is not the one in the story.
        MachineType::DesignAgent => {
            let same = next_random(&mut w.state) < CLIENTS.same_design;
            let story = w.new_item(ItemKind::DesignedStory);
            vec![Item { misread: consumed[0].misread || same, ..story }]
        }
        MachineType::DesignStudio if work(m).same_design => {
            let same = next_random(&mut w.state) < CLIENTS.same_design;
            let story = w.new_item(ItemKind::DesignedStory);
            vec![Item { misread: consumed[0].misread || same, ..story }]
        }
        MachineType::WhiteboardRoom if consumed[0].misread => {
            w.state.stats.trashed += 1;
            vec![]
        }
        // The client looks at each before paying.
        MachineType::DemoRoom => {
            let mut accepted = vec![];
            for feature in consumed {
                if feature.misread {
                    w.state.stats.sent_back += 1;
                    let again = w.new_item(ItemKind::CorrectedStory);
                    m.rejects.push(again);
                } else {
                    accepted.push(w.new_item(ItemKind::AcceptedFeature));
                }
            }
            accepted
        }
        // A reviewer reads every line: every defective block is rejected, fake-green ones included.
        MachineType::SeniorDesk => {
            let (bad, good): (Vec<_>, Vec<_>) = consumed.iter().cloned().partition(|b| b.defective);
            for block in bad {
                reject(w, m, block);
            }
            good.into_iter().map(|block| Item { validated: true, ..block }).collect()
        }
        _ if work(m).sells.is_some() => {
            let kind = work(m).sells.unwrap();
            ship(w, kind, false);
            World::count(m, FlowDir::Out, kind.key(), 1);
            vec![]
        }
        _ => {
            let misread = misread_like(w, consumed);
            let kind = work(m).output.expect("producers have an output");
            (0..work(m).batch.unwrap_or(1)).map(|_| Item { misread, ..w.new_item(kind) }).collect()
        }
    }
}

/// What is made out of several things is as right or as wrong as one of them, whichever the client notices.
fn misread_like(w: &mut World, consumed: &[Item]) -> bool {
    let wrong = consumed.iter().filter(|i| i.misread).count();
    wrong > 0 && next_random(&mut w.state) * (consumed.len() as f64) < wrong as f64
}

/// A block that a coder agent writes: a story that was planned first leaves less to get wrong.
fn agent_block(w: &mut World, m: &MachineEntity, consumed: &[Item]) -> Item {
    let misread = misread_like(w, consumed);
    let block = code_block(w, m.model.as_deref().expect("coders run a model"), planned(consumed));
    Item { misread, ..block }
}

fn planned(consumed: &[Item]) -> bool {
    consumed.iter().any(|i| i.kind == ItemKind::PlannedStory)
}

/// A batch of tickets is answered: some customers renew, some have found a bug, somebody has an idea.
fn answer(w: &mut World, m: &mut MachineEntity, how: AnswersDef) -> Vec<Item> {
    w.state.stats.answered += how.batch as u64;
    w.state.tickets = (w.state.tickets + how.back).min(TICKETS.most);
    if w.state.campaign {
        w.state.company.cash += how.renewals * renewal_value(&w.state);
    }
    for _ in 0..how.bugs {
        let bug = w.new_item(ItemKind::Bug);
        m.bugs.get_or_insert_with(Vec::new).push(bug);
    }
    (0..how.requests).map(|_| w.new_item(ItemKind::Request)).collect()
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
    let docs = get_model(m.model.as_deref().expect("coders run a model")).docs_per_block * docs_factor(&w.state);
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

/// An office turns a story into code blocks, and each block may also make a bug, which leaves by the bug port.
fn write_code(w: &mut World, m: &mut MachineEntity, consumed: &[Item]) -> Vec<Item> {
    let how = work(m).writes_code.expect("offices write code");
    let rate = BUGS.rate * how.bugs * bug_factor(&w.state) * if planned(consumed) { BUGS.planned } else { 1.0 };
    let misread = misread_like(w, consumed);
    let mut blocks = vec![];
    for _ in 0..how.blocks as usize {
        let block = w.new_item(ItemKind::Code);
        blocks.push(Item { misread, ..block });
        record_work(&mut w.state, human_share_of(m));
        if next_random(&mut w.state) < rate {
            let bug = w.new_item(ItemKind::Bug);
            m.bugs.get_or_insert_with(Vec::new).push(bug);
        }
    }
    blocks
}

/// An eval bench tests each block with tests its author never saw: a defective one is rejected, and a
/// fake-green one stops looking good. It writes a report when it has tested enough blocks; with nowhere
/// to put it, it keeps testing and the report waits.
fn test_code(w: &mut World, m: &mut MachineEntity, consumed: &[Item]) -> Vec<Item> {
    let def = work(m);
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

pub fn code_block(w: &mut World, model: &str, planned: bool) -> Item {
    let def = get_model(model);
    let r = next_random(&mut w.state);
    let less = if planned { BUGS.planned } else { 1.0 };
    let defective = r < (def.defect_rate + def.fake_green_rate) * less;
    let fake_green = defective && r >= def.defect_rate * less;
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
pub fn model_ready(w: &World, def: &BuildingDef) -> bool {
    def.requires_model.is_none_or(|m| w.state.model_unlocked(m))
}

/// Whether a machine has room to store what its next cycle makes (Satisfactory-style output storage).
pub fn has_room(m: &MachineEntity) -> bool {
    if work(m).tests_code.is_some() {
        // reports never hold up the code
        return m.rejects.is_empty() && m.passed.as_ref().is_none_or(Vec::is_empty);
    }
    if m.output.len() >= work(m).storage.unwrap_or(1) || !m.rejects.is_empty() {
        return false;
    }
    (m.bugs.as_ref().map_or(0, Vec::len) as f64) < BUGS.storage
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
