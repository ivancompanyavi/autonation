//! Stage 5: generators burn down, the training run advances, tutorial steps are checked, then the
//! company (valuation, history, benchmarks, remarks, sprints, findings) catches up with the tick. Funding rounds close
//! when the player buys their pitch (upgrades.rs), not here.

use crate::clients::update_orders;
use crate::company::update_company;
use crate::config::research;
use crate::jobs::update_jobs;
use crate::research::look_for_findings;
use crate::sprints::update_sprints;
use crate::tutorial::check_tutorial;
use crate::types::LineType;
use crate::world::{EventLevel, World};

use super::generation::is_burner;

pub fn stage_consumption(w: &mut World) {
    let layout = w.layout();
    for &id in &layout.machines {
        let m = w.state.machine_mut(id).unwrap();
        if is_burner(m.ty) && m.burn > 0.0 {
            m.burn -= 1.0;
        }
    }

    if let Some(t) = w.state.training.as_ref() {
        let r = research(&t.research).expect("training a known research");
        let idx = w.training_network();
        let ratio = if idx >= 0 {
            w.nets[LineType::ComputeLine as usize][idx as usize].ratio
        } else {
            0.0
        };
        let t = w.state.training.as_mut().unwrap();
        t.progress += ratio;
        if t.progress >= r.ticks {
            w.state.training = None;
            w.state.completed_research.push(r.id.to_string());
            if !w.state.model_unlocked(r.unlocks_model) {
                w.state.unlocked_models.push(r.unlocks_model.to_string());
                w.state
                    .stats
                    .shipped_since
                    .insert(r.unlocks_model.to_string(), 0);
            }
            w.emit(
                EventLevel::Success,
                format!(
                    "Model {} is ready: the smartest model ever created.",
                    r.unlocks_model
                ),
            );
            if let Some(n) = r.narration {
                w.narrate(n, EventLevel::Info);
            }
        }
    }

    check_tutorial(w);
    update_company(w);
    update_sprints(w);
    look_for_findings(w);
    update_jobs(w);
    update_orders(w);
}
