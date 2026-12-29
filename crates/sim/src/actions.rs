//! Player actions other than move and undo: build, remove, rotate, models, training, clearing jams.

use crate::blueprint::{
    check_blueprint, editable_blueprint, in_blueprint, model_designer_unlocked,
};
use crate::cash::{pay, pay_to_build, price_of, refund};
use crate::clients::{learn_recipe, take_order};
use crate::config::{
    ConnectionType, LinkDef, LinkRoute, MODELS, PieceType, PortKind, building, milestone, model_order, piece, research, tiers_of,
};
use crate::entities::{has_filter, is_agent, size_of};
use crate::grid::{opposite, rotate_cw};
use crate::jobs::{clear_room, hand_over, in_a_shop, is_fixture, room_changed, take_job};
use crate::humans::{become_step, ladder_position};
use crate::links::{Partner, link_of, partner, peer_of};
use crate::moves::do_move;
use crate::ports::ports_of;
use crate::recipes::set_recipe;
use crate::staff::{assign, free_all, hire, let_go, name_of, relieve};
use crate::stock::buy_gear;
use crate::tutorial::{is_unlocked, skip_tutorial};
use crate::types::{
    Action, ActionKind, BeltEntity, BeltTag, Dir, Entity, EntityType, Layer, LineEntity,
    MachineEntity, RemoveLayer, TrainingRun,
};
use crate::upgrades::{best_tier, buy_pitch, buy_upgrade, tier_open};
use crate::world::{EventLevel, World};

const CAME_WITH_THE_ROOM: &str = "That came with the room. It stays where it is.";

pub fn apply_action(w: &mut World, a: &Action) {
    match &a.kind {
        ActionKind::Place {
            ty,
            x,
            y,
            dir,
            model,
            tier,
        } => place(
            w,
            *ty,
            *x,
            *y,
            dir.unwrap_or(1),
            model.as_deref(),
            tier.unwrap_or(0),
        ),
        ActionKind::Remove { x, y, layer } => remove(w, *x, *y, *layer),
        ActionKind::Rotate { x, y } => {
            let Some(id) = w.id_at(*x, *y, Layer::Building) else {
                return w.warn("Nothing to rotate there.");
            };
            if is_fixture(&w.state.entities[&id]) {
                return w.warn(CAME_WITH_THE_ROOM);
            }
            let e = w.state.entities.get_mut(&id).unwrap();
            if link_of(e.ty()).is_some_and(|l| !l.routes.contains(&LinkRoute::Floors)) {
                return w.warn("It faces the building it leads to.");
            }
            e.set_dir(rotate_cw(e.dir()));
            w.invalidate();
            room_changed(w, *x, *y);
        }
        ActionKind::SetModel { x, y, model } => {
            let id = w.id_at(*x, *y, Layer::Building);
            let Some(id) = id.filter(|id| is_agent(w.state.entities[id].ty())) else {
                return w.warn("Only agents run models.");
            };
            if !w.state.model_unlocked(model) {
                return w.warn(format!("Model {model} is not available yet."));
            }
            w.state.machine_mut(id).unwrap().model = Some(model.clone());
            room_changed(w, *x, *y);
        }
        ActionKind::Upgrade { x, y } => {
            let id = w.id_at(*x, *y, Layer::Building);
            if in_a_shop(&w.state, *x, *y) && id.is_none_or(|id| !is_agent(w.state.entities[&id].ty())) {
                return w.warn("Belts and lines in a shop come in one speed.");
            }
            if let Some(bid) = id.filter(|id| w.state.entities[id].ty() == EntityType::Belt) {
                return raise_tier(w, bid);
            }
            if let Some(lid) = id.filter(|id| link_of(w.state.entities[id].ty()).is_some()) {
                return raise_link(w, lid);
            }
            let Some(id) = id.filter(|id| is_agent(w.state.entities[id].ty())) else {
                // Every line on the cell (power and compute can share one) rises; warn only if none can.
                let lines: Vec<u32> = [Layer::ComputeLine, Layer::PowerLine]
                    .into_iter()
                    .filter_map(|l| w.id_at(*x, *y, l))
                    .collect();
                if lines.is_empty() {
                    return w.warn("Only agents, belts and lines can be upgraded.");
                }
                let raisable: Vec<u32> = lines
                    .iter()
                    .copied()
                    .filter(|l| {
                        let line = w.state.entities[l].as_line().unwrap();
                        line.tier < best_tier(&w.state, ConnectionType::of(line.ty.into()).unwrap())
                    })
                    .collect();
                if raisable.is_empty() {
                    return raise_tier(w, lines[0]);
                }
                for l in raisable {
                    raise_tier(w, l);
                }
                return;
            };
            let m = w.state.machine(id).unwrap();
            let current = m.model.clone().unwrap_or_default();
            let ty = m.ty;
            let Some(next) = next_model(w, &current) else {
                return w.warn(format!(
                    "Model {current} is already the smartest model ever created."
                ));
            };
            w.state.machine_mut(id).unwrap().model = Some(next.to_string());
            room_changed(w, *x, *y);
            w.emit(
                EventLevel::Info,
                format!("Upgraded {} to model {next}.", ty.key()),
            );
        }
        ActionKind::Automate { x, y } => automate(w, *x, *y),
        ActionKind::Hire { x, y, level } => hire(w, *x, *y, *level),
        ActionKind::Assign { x, y, worker } => assign(w, *x, *y, *worker),
        ActionKind::Relieve { worker } => relieve(w, *worker),
        ActionKind::LetGo { worker } => let_go(w, *worker),
        ActionKind::StartTraining { research, x, y } => start_training(w, research, *x, *y),
        ActionKind::Buy { upgrade } => buy_upgrade(w, upgrade),
        ActionKind::Pitch => buy_pitch(w),
        ActionKind::TakeJob { job } => take_job(w, job),
        ActionKind::HandOver { job } => hand_over(w, job),
        ActionKind::ClearRoom { job } => clear_room(w, job),
        ActionKind::ClearJam { x, y } => clear_jam(w, *x, *y),
        ActionKind::SetFilter { x, y, item } => {
            let id = w.id_at(*x, *y, Layer::Building);
            let Some(m) = id
                .and_then(|id| w.state.machine_mut(id))
                .filter(|m| has_filter(m.ty))
            else {
                return w.warn("Only smart splitters choose an item.");
            };
            m.filter = *item;
        }
        ActionKind::TakeOrder { client } => take_order(w, client),
        ActionKind::LearnRecipe { client, recipe } => learn_recipe(w, client, recipe),
        ActionKind::BuyGear { id } => buy_gear(w, id),
        ActionKind::SetRecipe { x, y, recipe } => set_recipe(w, *x, *y, recipe),
        ActionKind::Move { .. } => do_move(w, &a.kind),
        ActionKind::BlueprintPlace { model, piece, x, y } => {
            blueprint_place(w, model, *piece, *x, *y)
        }
        ActionKind::BlueprintRemove { model, x, y } => {
            if !designer_ready(w, model) {
                return;
            }
            let bp = editable_blueprint(&mut w.state, model);
            bp.draft
                .as_mut()
                .unwrap()
                .retain(|p| p.x != *x || p.y != *y);
        }
        ActionKind::BlueprintApply { model } => blueprint_apply(w, model),
        ActionKind::SkipTutorial => skip_tutorial(w),
        ActionKind::DismissTip { tip } => {
            let seen = &mut w.state.tutorial.tips_seen;
            if !seen.contains(tip) {
                seen.push(tip.clone());
            }
        }
        ActionKind::Pin { item } => crate::goals::pin(w, *item),
        ActionKind::BlueprintDiscard { model } => {
            if !designer_ready(w, model) {
                return;
            }
            editable_blueprint(&mut w.state, model).draft = None;
        }
        // Undo is handled by the Sim, which owns the history.
        ActionKind::Undo => {}
    }
}

fn designer_ready(w: &mut World, model: &str) -> bool {
    if !model_designer_unlocked(&w.state) {
        w.warn("The model designer opens when you close the Series A round.");
        return false;
    }
    if !w.state.model_unlocked(model) {
        w.warn(format!("Model {model} is not available yet."));
        return false;
    }
    true
}

fn blueprint_place(w: &mut World, model: &str, p: PieceType, x: i32, y: i32) {
    if !designer_ready(w, model) {
        return;
    }
    let def = piece(p);
    if !in_blueprint(x, y) {
        return w.warn("Outside the blueprint.");
    }
    let bp = editable_blueprint(&mut w.state, model);
    let mut draft: Vec<_> = bp
        .draft
        .clone()
        .unwrap()
        .into_iter()
        .filter(|q| q.x != x || q.y != y)
        .collect();
    let same = draft.iter().filter(|q| q.piece == p).count();
    if same >= def.max {
        return w.warn(if p == PieceType::Decode {
            "Only one decode loop: decoding is sequential, each token waits for the one before, so a second loop cannot help."
                .to_string()
        } else {
            format!(
                "A blueprint holds at most {} {}{}.",
                def.max,
                def.name.to_lowercase(),
                if def.max > 1 { "s" } else { "" }
            )
        });
    }
    draft.push(crate::config::PlacedPiece { piece: p, x, y });
    bp.draft = Some(draft);
}

fn blueprint_apply(w: &mut World, model: &str) {
    if !designer_ready(w, model) {
        return;
    }
    let bp = editable_blueprint(&mut w.state, model);
    let draft = bp.draft.clone().unwrap();
    let check = check_blueprint(&draft);
    if !check.valid {
        return w.warn(format!(
            "Model {model} can't run this blueprint: {}",
            check.errors[0]
        ));
    }
    bp.applied = draft;
    bp.draft = None;
    w.emit(
        EventLevel::Success,
        format!("Model {model} redeployed with the new blueprint. Same model, new speed: no training needed."),
    );
}

/// Move a building one step up its job ladder (Design doc: "From humans to AI"), for good: people come back
/// to a job only in a new building. Steps unlock with the building they turn into.
fn automate(w: &mut World, x: i32, y: i32) {
    let id = w.id_at(x, y, Layer::Building);
    let pos = id
        .and_then(|id| w.state.machine(id))
        .and_then(|m| ladder_position(m.ty));
    let (Some(id), Some(pos)) = (id, pos) else {
        return w.warn("Only offices, human jobs and agents can be automated.");
    };
    let Some(step) = pos.ladder.get(pos.index + 1) else {
        return w.warn("Fully automated already. Nobody left to replace.");
    };
    let name = building(step.ty).name;
    if !is_unlocked(&w.state, step.ty.into()) {
        return w.warn(format!(
            "A {} is not available yet: go on with the sprints, or close the next funding round.",
            name.to_lowercase()
        ));
    }
    let price = step.price.unwrap_or(0.0);
    if !pay(w, price, &format!("automating to a {}", name.to_lowercase())) {
        return;
    }
    if w.state.campaign && price > 0.0 {
        let m = w.state.machine_mut(id).unwrap();
        m.paid = Some(m.paid.unwrap_or(0.0) + price);
    }
    let who = w.state.machine(id).unwrap().staff.first().map_or("Nobody", |s| name_of(s.id));
    become_step(w, id, step);
    w.emit(EventLevel::Info, step.arrive.replace("{name}", who));
}

pub fn next_model(w: &World, current: &str) -> Option<&'static str> {
    let order = model_order(current);
    let mut ids: Vec<&'static str> = MODELS
        .iter()
        .map(|m| m.id)
        .filter(|id| w.state.model_unlocked(id) && model_order(id) > order)
        .collect();
    ids.sort_by_key(|id| model_order(id));
    ids.first().copied()
}

/// Whether `ty` fits with its top-left cell at (x, y): inside the map, where the campus allows it, and on free cells of its layer.
pub fn can_place(w: &mut World, ty: EntityType, x: i32, y: i32) -> Result<(), &'static str> {
    if !is_unlocked(&w.state, ty) {
        return Err("Locked: it is not open yet.");
    }
    if let (Some(_), EntityType::Machine(mt)) = (link_of(ty), ty) {
        let there = partner(mt, x, y)?;
        let layout = w.layout();
        if layout.refusal(ty, there.x, there.y).is_some() {
            return Err("The other end would stand in an area you don't own yet: buy it in Research");
        }
        if layout.at(Layer::Building, there.x, there.y) != 0 {
            return Err("The other end has no room: that space is taken");
        }
    }
    let size = size_of(ty);
    let layer = Layer::of(ty);
    let layout = w.layout();
    for dy in 0..size {
        for dx in 0..size {
            if !w.in_bounds(x + dx, y + dy) {
                return Err("Out of the map.");
            }
            if let Some(why) = layout.refusal(ty, x + dx, y + dy) {
                return Err(why);
            }
            if layout.layer(layer)[w.cell(x + dx, y + dy)] != 0 {
                return Err("That space is taken.");
            }
        }
    }
    Ok(())
}

pub fn place(
    w: &mut World,
    ty: EntityType,
    x: i32,
    y: i32,
    dir: Dir,
    model: Option<&str>,
    tier: i64,
) {
    if let Err(reason) = can_place(w, ty, x, y) {
        return w.warn(reason);
    }
    let link = link_of(ty);
    let tier = match ConnectionType::of(ty).or(link.map(|l| l.carries)) {
        None => 0,
        Some(c) => {
            if tier < 0 || !tier_open(&w.state, c, tier as usize) {
                let name = if tier < 0 {
                    None
                } else {
                    match link {
                        Some(l) => l.tiers.get(tier as usize).map(|t| t.name),
                        None => tiers_of(c).get(tier as usize).map(|t| t.name),
                    }
                };
                return w.warn(format!(
                    "{} is not open yet: buy it in Research.",
                    name.unwrap_or("That tier")
                ));
            }
            tier as usize
        }
    };
    let tier = if in_a_shop(&w.state, x, y) { 0 } else { tier };
    let id = w.state.next_id;
    w.state.next_id += 1;
    let mut entity = match ty {
        EntityType::Belt => Entity::Belt(BeltEntity {
            id,
            ty: BeltTag::Belt,
            x,
            y,
            dir,
            paid: None,
            tier,
            item: None,
            progress: 0,
            passed: None,
            last_in: None,
        }),
        EntityType::Line(kind) => Entity::Line(LineEntity {
            id,
            ty: kind,
            x,
            y,
            dir,
            paid: None,
            tier,
        }),
        EntityType::Machine(mt) => {
            let mut agent_model = None;
            if is_agent(ty) {
                let chosen = model
                    .map(str::to_string)
                    .unwrap_or_else(|| w.newest_model());
                if !w.state.model_unlocked(&chosen) {
                    return w.warn(format!("Model {chosen} is not available yet."));
                }
                agent_model = Some(chosen);
            }
            Entity::Machine(MachineEntity::new(id, mt, x, y, dir, agent_model))
        }
    };
    let Some(paid) = pay_to_build(w, ty, tier, x, y) else {
        return;
    };
    if paid > 0.0 {
        entity.set_paid(Some(paid));
    }
    w.state.entities.insert(id, entity);
    if let (Some(l), EntityType::Machine(mt)) = (link, ty) {
        pair_up(w, id, l, partner(mt, x, y).expect("can_place found it"), tier);
    }
    w.invalidate();
    room_changed(w, x, y);
}

/// Put the other end of the link `id` where it belongs, and tie the two together.
fn pair_up(w: &mut World, id: u32, l: &LinkDef, there: Partner, tier: usize) {
    let other = w.state.next_id;
    w.state.next_id += 1;
    let m = w.state.machine_mut(id).expect("the end just placed");
    if let Some(dir) = there.dir {
        m.dir = dir;
    }
    (m.peer, m.tier) = (Some(other), Some(tier));
    let mut end = MachineEntity::new(other, l.other, there.x, there.y, m.dir, None);
    (end.peer, end.tier) = (Some(id), Some(tier));
    w.state.entities.insert(other, Entity::Machine(end));
}

/// The Upgrade tool on a link: both ends rise to the best tier open for what they carry.
fn raise_link(w: &mut World, id: u32) {
    let m = w.state.machine(id).expect("a link is a machine");
    let (ty, now, peer) = (m.ty, m.tier.unwrap_or(0), m.peer);
    let l = building(ty).link.as_ref().expect("checked by the caller");
    let target = best_tier(&w.state, l.carries);
    if now >= target {
        return w.warn(match l.tiers.get(now + 1) {
            Some(next) => format!("{}: already the best open tier. {} opens with {}s, in Research.", l.tiers[now].name, next.name, tiers_of(l.carries)[now + 1].name.to_lowercase()),
            None => format!("{}: already the best there is.", l.tiers[now].name),
        });
    }
    // the price is on the end the player places
    let priced = if l.entrance { ty } else { l.other };
    let cost = price_of(priced.into(), target) - price_of(priced.into(), now);
    if !pay(w, cost, &format!("a {}", l.tiers[target].name.to_lowercase())) {
        return;
    }
    let campaign = w.state.campaign;
    for end in [Some(id), peer].into_iter().flatten() {
        let Some(m) = w.state.machine_mut(end) else { continue };
        m.tier = Some(target);
        if campaign && end == id {
            m.paid = Some(m.paid.unwrap_or(0.0) + cost);
        }
    }
    w.invalidate();
}

/// The Upgrade tool on a belt or line: raise it to the fastest open tier, paying the difference in
/// price (refunds on removal then give back the whole amount paid).
fn raise_tier(w: &mut World, id: u32) {
    let e = &w.state.entities[&id];
    let c = ConnectionType::of(e.ty()).expect("only belts and lines have tiers");
    let now = match e {
        Entity::Belt(b) => b.tier,
        Entity::Line(l) => l.tier,
        Entity::Machine(_) => unreachable!(),
    };
    let tiers = tiers_of(c);
    let target = best_tier(&w.state, c);
    if now >= target {
        return w.warn(match tiers.get(now + 1) {
            Some(next) => format!(
                "{}: already the fastest open tier. {}s open in Research.",
                tiers[now].name, next.name
            ),
            None => format!("{}: already the fastest there is.", tiers[now].name),
        });
    }
    let cost = price_of(c.entity_type(), target) - price_of(c.entity_type(), now);
    if !pay(w, cost, &format!("a {}", tiers[target].name.to_lowercase())) {
        return;
    }
    let campaign = w.state.campaign;
    let e = w.state.entities.get_mut(&id).unwrap();
    if campaign {
        e.set_paid(Some(e.paid().unwrap_or(0.0) + cost));
    }
    match e {
        Entity::Belt(b) => b.tier = target,
        Entity::Line(l) => l.tier = target,
        Entity::Machine(_) => {}
    }
    w.invalidate();
}

pub fn remove(w: &mut World, x: i32, y: i32, layer: Option<RemoveLayer>) {
    let layers: Vec<Layer> = match layer {
        Some(l) => vec![l.into()],
        None => vec![Layer::Building, Layer::ComputeLine, Layer::PowerLine],
    };
    for l in layers {
        if let Some(id) = w.id_at(x, y, l) {
            if is_fixture(&w.state.entities[&id]) {
                return w.warn(CAME_WITH_THE_ROOM);
            }
            if in_a_shop(&w.state, x, y) {
                // the client's budget is what doesn't stand in the room: nothing to pay back
                w.state.entities.remove(&id);
                w.invalidate();
                return room_changed(w, x, y);
            }
            // a link goes with its other end
            for end in [Some(id), peer_of(w, id)].into_iter().flatten() {
                let paid = w.state.entities[&end].paid().unwrap_or(0.0);
                refund(w, paid);
                let gone = w.state.entities.remove(&end);
                // whoever worked there waits for another post
                if let Some(Entity::Machine(m)) = gone {
                    free_all(&mut w.state, m.staff);
                }
            }
            w.invalidate();
            return;
        }
    }
}

pub fn start_training(w: &mut World, research_id: &str, x: i32, y: i32) {
    let Some(r) = research(research_id) else {
        return w.warn(format!("Unknown research {research_id}."));
    };
    if w.state.training.is_some() {
        return w.warn("A training run is already in progress.");
    }
    if w.state.completed_research.iter().any(|c| c == r.id) {
        return w.warn(format!("{} is already done.", r.name));
    }
    if !w.state.milestone_reached(r.requires_milestone) {
        return w.warn(format!(
            "{} needs the {} round closed first.",
            r.name,
            round_of(r.requires_milestone)
        ));
    }
    if let Some(before) = r.after.filter(|m| !w.state.model_unlocked(m)) {
        return w.warn(format!("{} starts from model {before}: train that one first.", r.name));
    }
    if w.compute_network_at(x, y).is_none() {
        return w.warn("Pick a compute line or server to train on.");
    }
    if !pay(w, r.price, r.name) {
        return;
    }
    w.state.training = Some(TrainingRun {
        research: r.id.to_string(),
        x,
        y,
        progress: 0.0,
    });
    w.emit(
        EventLevel::Info,
        format!(
            "{} started. Production will slow while the GPUs dream.",
            r.name
        ),
    );
}

fn round_of(index: u32) -> String {
    milestone(index)
        .map(|m| m.round.to_string())
        .unwrap_or_else(|| format!("milestone {index}"))
}

pub fn clear_jam(w: &mut World, x: i32, y: i32) {
    let Some(id) = w.id_at(x, y, Layer::Building) else {
        return;
    };
    let mut belts = vec![];
    match &w.state.entities[&id] {
        Entity::Belt(_) => belts.push(id),
        Entity::Machine(m) => {
            for p in ports_of(m.ty, m.x, m.y, m.dir) {
                if p.kind != PortKind::In {
                    continue;
                }
                if let Some(bid) = w.id_at(p.ox, p.oy, Layer::Building) {
                    if let Some(Entity::Belt(b)) = w.state.entities.get(&bid) {
                        if b.item.is_some() && b.dir == opposite(p.side) {
                            belts.push(bid);
                        }
                    }
                }
            }
        }
        Entity::Line(_) => {}
    }
    for bid in belts {
        let b = w.state.belt_mut(bid).unwrap();
        if b.item.is_some() {
            b.item = None;
            b.progress = 0;
            w.state.stats.trashed += 1;
        }
    }
    if let Some(m) = w.state.machine_mut(id) {
        m.jammed = false;
    }
}
