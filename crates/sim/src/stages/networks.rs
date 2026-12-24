//! Stage 2: each power and compute network's supply, demand and ratio for this tick.

use crate::areas::compute_factor;
use crate::config::{Unit, building, research};
use crate::entities::{compute_demand, needs_power, power_demand, work};
use crate::layout::{Layout, NetDef};
use crate::types::{Entity, LineType, src};
use crate::upgrades::upgrade_supply;
use crate::world::{NetworkInfo, World};

use super::generation::is_burner;

pub fn stage_networks(w: &mut World, layout: &Layout) {
    let state = &w.state;
    let power: Vec<NetworkInfo> = layout.networks[LineType::PowerLine as usize]
        .iter()
        .enumerate()
        .map(|(index, n)| {
            let mut supply = 0.0;
            let mut demand = 0.0;
            for id in &n.machines {
                let m = state.machine(*id).expect("network machines exist");
                if is_burner(m.ty) && m.burn > 0.0 {
                    supply += building(m.ty).supplies.unwrap().amount * upgrade_supply(state, m.ty);
                }
                if building(m.ty).fixture {
                    supply += building(m.ty).supplies.filter(|s| s.unit == Unit::MW).map_or(0.0, |s| s.amount);
                }
                demand += power_demand(m, src(state));
            }
            net_info(LineType::PowerLine, index, n, supply, demand)
        })
        .collect();
    let training_net = if state.training.is_some() {
        training_network_index(w, layout)
    } else {
        -1
    };
    let state = &w.state;
    let training_demand = state
        .training
        .as_ref()
        .map(|t| {
            research(&t.research)
                .expect("training a known research")
                .compute_demand
        })
        .unwrap_or(0.0);
    let compute: Vec<NetworkInfo> = layout.networks[LineType::ComputeLine as usize]
        .iter()
        .enumerate()
        .map(|(index, n)| {
            let mut supply = 0.0;
            let mut demand = if index as i32 == training_net {
                training_demand
            } else {
                0.0
            };
            for id in &n.machines {
                let m = state.machine(*id).expect("network machines exist");
                if let Some(s) = building(m.ty).supplies.filter(|s| s.unit == Unit::TokS) {
                    // Servers turn power into compute: they supply in proportion to their own power ratio.
                    let p_ratio = layout.net_of_machine[LineType::PowerLine as usize]
                        .get(&m.id)
                        .map(|&i| power[i].ratio)
                        .unwrap_or(if needs_power(work(m)) { 0.0 } else { 1.0 });
                    supply += s.amount * upgrade_supply(state, m.ty) * compute_factor(state, m.x, m.y) * p_ratio;
                }
                demand += compute_demand(m, src(state));
            }
            net_info(LineType::ComputeLine, index, n, supply, demand)
        })
        .collect();
    w.nets = [power, compute];
}

fn net_info(kind: LineType, index: usize, n: &NetDef, supply: f64, demand: f64) -> NetworkInfo {
    let usable = supply.min(n.capacity);
    let ratio = if demand <= 0.0 {
        1.0
    } else {
        (usable / demand).min(1.0)
    };
    NetworkInfo {
        kind,
        index,
        supply,
        demand,
        capacity: n.capacity,
        ratio,
        machines: n.machines.clone(),
    }
}

pub fn training_network_index(w: &World, layout: &Layout) -> i32 {
    let Some(t) = w.state.training.as_ref() else {
        return -1;
    };
    if !w.in_bounds(t.x, t.y) {
        return -1;
    }
    let c = w.cell(t.x, t.y);
    let idx = layout.net_of_cell[LineType::ComputeLine as usize][c];
    if idx >= 0 {
        return idx;
    }
    let id = layout.building[c];
    if let Some(Entity::Machine(m)) = w.state.entities.get(&id) {
        if building(m.ty)
            .supplies
            .is_some_and(|s| s.unit == Unit::TokS)
        {
            return layout.net_of_machine[LineType::ComputeLine as usize]
                .get(&m.id)
                .map(|&i| i as i32)
                .unwrap_or(-1);
        }
    }
    -1
}
