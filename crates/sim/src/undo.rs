//! Undo history for build actions. Player history, not game state: never saved.

use std::collections::BTreeMap;

use indexmap::IndexMap;

use crate::jobs::room_changed;
use crate::cash::money;
use crate::config::UNDO_LIMIT;
use crate::recipes::empty;
use crate::types::{Action, ActionKind, Entity, ItemKind, Worker};
use crate::world::{EventLevel, World};

/// Actions that change what is where, and so can be undone.
pub fn undoable(a: &ActionKind) -> bool {
    matches!(
        a,
        ActionKind::Place { .. }
            | ActionKind::Remove { .. }
            | ActionKind::Rotate { .. }
            | ActionKind::SetModel { .. }
            | ActionKind::Upgrade { .. }
            | ActionKind::Automate { .. }
            | ActionKind::Move { .. }
            | ActionKind::SetFilter { .. }
            | ActionKind::SetRecipe { .. }
            | ActionKind::ClearRoom { .. }
            | ActionKind::Hire { .. }
            | ActionKind::Assign { .. }
            | ActionKind::Relieve { .. }
            | ActionKind::LetGo { .. }
    )
}

#[derive(Clone, Debug)]
struct Step {
    group: Option<f64>,
    /// entity id -> how it was before the step (None = it did not exist)
    before: IndexMap<u32, Option<Entity>>,
    /// $ the step took from the bank (negative: it refunded); undoing gives it back
    spent: f64,
    /// who was without a post before the step
    bench: Vec<Worker>,
}

#[derive(Clone, Debug, Default)]
pub struct UndoHistory {
    steps: Vec<Step>,
}

impl UndoHistory {
    pub fn depth(&self) -> usize {
        self.steps.len()
    }

    /// Apply a build action and remember what it changed, merging into the last step if it shares a group.
    pub fn record(&mut self, w: &mut World, a: &Action, apply: impl FnOnce(&mut World)) {
        let before: BTreeMap<u32, Entity> = w.state.entities.clone();
        let cash = w.state.company.cash;
        let bench = w.state.bench.clone();
        apply(w);
        let spent = cash - w.state.company.cash;
        let mut changed: IndexMap<u32, Option<Entity>> = IndexMap::new();
        for (id, old) in &before {
            match w.state.entities.get(id) {
                Some(now) if same_placement(old, now) => {}
                _ => {
                    changed.insert(*id, Some(old.clone()));
                }
            }
        }
        for id in w.state.entities.keys() {
            if !before.contains_key(id) {
                changed.insert(*id, None);
            }
        }
        if changed.is_empty() && bench == w.state.bench {
            return;
        }
        if let Some(last) = self.steps.last_mut() {
            if a.group.is_some() && last.group == a.group {
                // The earliest state of each entity in the step wins.
                for (id, old) in changed {
                    last.before.entry(id).or_insert(old);
                }
                last.spent += spent;
                return;
            }
        }
        self.steps.push(Step {
            group: a.group,
            before: changed,
            spent,
            bench,
        });
        if self.steps.len() > UNDO_LIMIT {
            self.steps.remove(0);
        }
    }

    pub fn undo(&mut self, w: &mut World) {
        let Some(step) = self.steps.pop() else {
            return w.emit(EventLevel::Info, "Nothing to undo.");
        };
        // Undoing a removal buys the building back at the refund it gave; never below zero.
        let cash = w.state.company.cash;
        if cash + step.spent < 0.0 {
            let cost = money(-step.spent);
            self.steps.push(step);
            return w.warn(format!(
                "Not enough cash to undo that: it costs {cost} and you have {}.",
                money(cash)
            ));
        }
        w.state.company.cash += step.spent;
        // everything that moves people is a step of its own, so nobody has moved since
        w.state.bench = step.bench;
        let touched = step.before.iter().filter_map(|(id, old)| old.as_ref().or_else(|| w.state.entities.get(id)));
        let touched: Vec<(i32, i32)> = touched.map(|e| (e.x(), e.y())).collect();
        for (x, y) in touched {
            room_changed(w, x, y);
        }
        for (id, old) in step.before {
            let Some(old) = old else {
                w.state.entities.remove(&id);
                continue;
            };
            match w.state.entities.get_mut(&id) {
                // An entity that only changed gets its placement back and keeps what it is carrying.
                Some(now) => restore_placement(now, &old),
                None => {
                    w.state.entities.insert(id, old);
                }
            }
        }
        w.invalidate();
    }
}

/// The fields a build action can change: where an entity is and what it is.
fn same_placement(a: &Entity, b: &Entity) -> bool {
    a.ty() == b.ty()
        && a.x() == b.x()
        && a.y() == b.y()
        && a.dir() == b.dir()
        && tier(a) == tier(b)
        && model(a) == model(b)
        && filter(a) == filter(b)
        && recipe(a) == recipe(b)
        && staff(a) == staff(b)
        && a.paid() == b.paid()
}

fn tier(e: &Entity) -> Option<usize> {
    match e {
        Entity::Belt(b) => Some(b.tier),
        Entity::Line(l) => Some(l.tier),
        Entity::Machine(m) => m.tier,
    }
}

fn model(e: &Entity) -> Option<&str> {
    e.as_machine().and_then(|m| m.model.as_deref())
}

fn filter(e: &Entity) -> Option<ItemKind> {
    e.as_machine().and_then(|m| m.filter)
}

fn recipe(e: &Entity) -> Option<&str> {
    e.as_machine().and_then(|m| m.recipe.as_deref())
}

fn staff(e: &Entity) -> &[Worker] {
    e.as_machine().map_or(&[], |m| &m.staff)
}

/// Put `old`'s placement on `now`. A model is only restored when the old entity had one.
fn restore_placement(now: &mut Entity, old: &Entity) {
    now.set_pos(old.x(), old.y());
    now.set_dir(old.dir());
    now.set_paid(old.paid());
    match (now, old) {
        (Entity::Belt(n), Entity::Belt(o)) => n.tier = o.tier,
        (Entity::Line(n), Entity::Line(o)) => {
            n.tier = o.tier;
            n.ty = o.ty;
        }
        (Entity::Machine(n), Entity::Machine(o)) => {
            n.ty = o.ty;
            n.filter = o.filter;
            n.staff = o.staff.clone();
            if n.recipe != o.recipe {
                n.recipe = o.recipe.clone();
                empty(n);
            }
            n.tier = o.tier;
            if o.model.is_some() {
                n.model = o.model.clone();
            }
        }
        _ => {}
    }
}
