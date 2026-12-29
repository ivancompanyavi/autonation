//! What the company is asked for right now, and what that is made of: the goal that interfaces show instead of a
//! list of things to build (Ivan, 2026-12-29). How to get there is `objectives.rs`, for whoever asks.

use crate::cash::charges;
use crate::config::{Opens, PINS, RESEARCH, RULES, SPRINTS, STARTING_ROUND, SprintGoal, TUTORIAL, TutorialGoal, building, milestone};
use crate::entities::{entity_name, one_inside, slots_of, words_inside};
use crate::objectives::newest_scored;
use crate::recipes::open_recipes;
use crate::sprints::{SprintView, of_round, people_at, sprint_view};
use crate::tutorial::unlocked_types;
use crate::types::{EntityType, ItemKind, MachineType};
use crate::upgrades::{next_pitch, pitch_product};
use crate::world::World;

/// How an item is made, in the first of the player's buildings that can.
#[derive(Clone, Debug, PartialEq)]
pub struct MadeView {
    pub item: ItemKind,
    /// how many come out at once, and what goes in
    pub makes: f64,
    pub from: Vec<(f64, ItemKind)>,
    pub place: MachineType,
    /// the recipe the building has to be set to, if it has several to choose from
    pub recipe: Option<&'static str>,
}

impl MadeView {
    /// "1 app = 3 AI features + 1 integration"
    pub fn words(&self) -> String {
        let much = |(n, k): &(f64, ItemKind)| format!("{n} {}", if *n == 1.0 { one_inside(*k) } else { words_inside(*k) });
        format!("{} = {}", much(&(self.makes, self.item)), self.from.iter().map(much).collect::<Vec<_>>().join(" + "))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct GoalView {
    /// the round being played
    pub round: &'static str,
    /// the sprint, or None in the onboarding and once only the pitch is left
    pub sprint: Option<SprintView>,
    /// which of how many goals of the round (or of the onboarding), from 1
    pub number: usize,
    pub of: usize,
    /// what is wanted
    pub text: String,
    /// how many of how many
    pub count: Option<(u64, u64)>,
    /// $ it takes, in a game that charges
    pub price: Option<f64>,
    /// what it is about, and how that is made
    pub item: Option<ItemKind>,
    pub made: Option<MadeView>,
    /// what else has to be so: the places that somebody still works in, a second office, a model
    pub also: Vec<String>,
    /// what changes for good once it is reached
    pub rule: Option<&'static str>,
    /// what opened last and has not been used yet
    pub new: Vec<String>,
}

/// How an item is made with what the player has, or None if it can't be, or comes out of nothing.
pub fn made(w: &World, item: ItemKind) -> Option<MadeView> {
    let types = unlocked_types(&w.state);
    types.iter().filter_map(|t| t.machine()).filter(|m| !building(*m).small && building(*m).link.is_none()).find_map(|place| {
        let def = building(place);
        let one = [(None, def)];
        let jobs: Vec<_> = if def.recipes.is_empty() { one.to_vec() } else { open_recipes(&w.state, place).map(|r| (Some(r), &r.work)).collect() };
        let several = jobs.len() > 1;
        jobs.into_iter().find_map(|(recipe, work)| {
            let slots = slots_of(work);
            // whoever only looks at it doesn't make it
            let passes = slots.iter().any(|s| s.kind == item);
            let makes = work.output.or(work.sells) == Some(item) && work.answers.is_none();
            (makes && !passes && !slots.is_empty()).then(|| MadeView {
                item,
                makes: work.writes_code.map_or(1.0, |c| c.blocks),
                from: slots.iter().map(|s| (s.per_cycle, s.kind)).collect(),
                place,
                recipe: recipe.filter(|_| several).map(|r| r.name),
            })
        })
    })
}

/// What is asked for now, or None in a sandbox.
pub fn goal_view(w: &mut World) -> Option<GoalView> {
    if !w.state.campaign || !w.state.campus {
        return None;
    }
    let closed = w.state.milestones_reached.len();
    let round = milestone(closed as u32).map_or(STARTING_ROUND, |m| m.round);
    let mut v = GoalView { round, sprint: None, number: 1, of: 1, text: String::new(), count: None, price: None, item: None, made: None, also: vec![], rule: None, new: news(w) };
    if let Some(step) = TUTORIAL.get(w.state.tutorial.step).filter(|_| !w.state.tutorial.done) {
        (v.number, v.of) = (w.state.tutorial.step + 1, TUTORIAL.len());
        v.text = step.objective.into();
        v.count = Some((0, 1));
        v.item = Some(match step.goal {
            TutorialGoal::Make(item) => item,
            TutorialGoal::Ship => ItemKind::Feature,
        });
    } else if let Some(s) = sprint_view(w) {
        (v.number, v.of) = (s.number, s.of);
        v.text = s.def.asks.into();
        v.count = (s.target > 1).then_some((s.count, s.target));
        v.rule = RULES.iter().find(|r| r.0 == s.def.id).map(|r| r.1);
        match s.def.goal {
            SprintGoal::Ship { item, .. } => v.item = Some(item),
            SprintGoal::ShipWith { item, building: ty, at_work, .. } => {
                v.item = Some(item);
                let there = crate::sprints::working(w, ty).count();
                if there < at_work {
                    v.also.push(format!("{} at work: {there} of {at_work}", plural(ty)));
                }
            }
            SprintGoal::Work { item, .. } => v.item = Some(item),
            SprintGoal::HandOver { nobody_in, .. } => v.also = nobody_in.iter().filter(|ty| people_at(w, &[**ty])).map(|ty| format!("Somebody still works in: {}", entity_name((*ty).into()).to_lowercase())).collect(),
            SprintGoal::Tickets { .. } | SprintGoal::Compute { .. } | SprintGoal::Model { .. } => {}
        }
        v.sprint = Some(s);
    } else if let Some(m) = next_pitch(&w.state) {
        let sprints = of_round(closed).count();
        (v.number, v.of) = (sprints, sprints);
        v.text = format!("Pitch the {} round", m.round);
        v.price = charges(&w.state).then_some(m.price);
        if let Some(p) = pitch_product(&w.state, m).filter(|p| !p.ready) {
            v.item = Some(p.kind);
            v.also.push(format!("{} shipped: {} of {}", crate::entities::item_words(p.kind), p.shipped, p.count));
        }
        if let Some(model) = m.requires_model.filter(|m| !w.state.model_unlocked(m)) {
            v.also.push(format!("Still to be trained: model {model}"));
        }
    } else {
        // after the IPO: the next model, or a score for the newest
        let newest = w.newest_model();
        let next = RESEARCH.iter().find(|r| r.after == Some(newest.as_str()));
        v.text = match next {
            Some(r) if newest_scored(w) || !RESEARCH.iter().any(|n| n.unlocks_model == newest && n.after.is_some()) => format!("Train model {}", r.unlocks_model),
            _ => format!("Put model {newest} on the benchmark"),
        };
    }
    v.made = v.item.and_then(|item| made(w, item));
    Some(v)
}

fn plural(ty: MachineType) -> String {
    format!("{}s", entity_name(ty.into()))
}

/// What the onboarding, the last sprint or the last pitch opened, as long as nothing has been done with it.
fn news(w: &World) -> Vec<String> {
    let st = &w.state;
    let stands = |ty: MachineType| st.entities.values().filter_map(|e| e.as_machine()).any(|m| m.ty == ty);
    if !st.tutorial.done {
        let opened = TUTORIAL.get(st.tutorial.step).map_or(&[][..], |s| s.unlocks);
        return opened.iter().filter_map(|t| t.machine()).filter(|m| !stands(*m)).map(|m| building(m).name.to_string()).collect();
    }
    let round = st.milestones_reached.len();
    let last = of_round(round).take_while(|s| st.sprints.done.iter().any(|d| d == s.id)).last();
    let Some(last) = last else {
        // the round has just begun: what no sprint opens. Links wait until there is somewhere to go
        let by_sprint = |ty: MachineType| SPRINTS.iter().any(|s| s.opens.contains(&Opens::Building(ty)));
        let fresh = |ty: &MachineType| {
            let def = building(*ty);
            round > 0 && def.requires_milestone == Some(round as u32) && def.link.is_none() && !def.small && !by_sprint(*ty) && !stands(*ty)
        };
        let open = unlocked_types(st);
        return MachineType::ALL.into_iter().filter(fresh).filter(|m| open.contains(&EntityType::Machine(*m))).map(|m| building(m).name.to_string()).collect();
    };
    let used = |ty: MachineType, id: &str| st.entities.values().filter_map(|e| e.as_machine()).any(|m| m.ty == ty && crate::recipes::does(m, id));
    last.opens
        .iter()
        .filter_map(|o| match *o {
            Opens::Building(ty) if building(ty).link.is_none() && !stands(ty) => Some(building(ty).name.to_string()),
            Opens::Recipe(ty, id) if !used(ty, id) => Some(crate::sprints::words(*o)),
            _ => None,
        })
        .collect()
}

/// Keep the recipe of an item on screen, or take it off.
pub fn pin(w: &mut World, item: ItemKind) {
    let pins = &mut w.state.tutorial.pins;
    if let Some(i) = pins.iter().position(|p| *p == item) {
        pins.remove(i);
    } else if pins.len() == PINS {
        w.warn(format!("Only {PINS} recipes can be pinned at once. Unpin one first."));
    } else {
        pins.push(item);
    }
}

/// The pinned recipes, in the order they were pinned.
pub fn pins_view(w: &World) -> Vec<MadeView> {
    w.state.tutorial.pins.iter().filter_map(|item| made(w, *item)).collect()
}
