//! The config tables as one JSON object, in the shape the TypeScript package exports them
//! (`packages/sim/src/generated/config.json`), so UIs read every number from the Rust sim. That package
//! plays on one open map, so the campus is left out: its areas, their upgrades and the links between them.

use serde_json::{json, Map, Value};

use crate::config::*;
use crate::entities::{LINE_TYPES, PLACEABLE};
use crate::grid::{DX, DY};
use crate::scenarios::{BASIC_LINE, GARAGE_LINE, SERIES_A_LINE};
use crate::types::{MachineType, StallReason};

/// The 2D game is frozen: what came after it stays out of its tables.
fn since_the_freeze(t: MachineType) -> bool {
    building(t).link.is_some()
        || building(t).small
        || matches!(
            t,
            MachineType::OverflowSplitter | MachineType::Manager | MachineType::TurbineHall | MachineType::GpuHall | MachineType::Swarm
                | MachineType::Finisher | MachineType::ComplianceDesk | MachineType::Simplifier
        )
}

fn v<T: serde::Serialize>(t: T) -> Value {
    serde_json::to_value(t).expect("config is plain data")
}

pub fn config_export() -> Value {
    let mut buildings = Map::new();
    for t in MachineType::ALL.into_iter().filter(|&t| !since_the_freeze(t)) {
        buildings.insert(t.key().into(), v(building(t)));
    }
    let mut developers = Map::new();
    for d in DEVELOPER_KINDS {
        developers.insert(d.key().into(), v(developer(*d)));
    }
    let mut pieces = Map::new();
    for (p, def) in PIECES {
        pieces.insert(p.key().into(), v(def));
    }
    let mut tips = Map::new();
    let mut alerts = Map::new();
    for r in StallReason::ALL {
        tips.insert(r.key().into(), v(stall_tip(r)));
    }
    for r in [
        StallReason::Jammed,
        StallReason::NoStaff,
        StallReason::NoPower,
        StallReason::NoCompute,
        StallReason::Blocked,
        StallReason::Starved,
    ] {
        alerts.insert(r.key().into(), v(stall_alert_ticks(r)));
    }
    let mut out = Map::new();
    out.insert("TICKS_PER_SECOND".into(), v(TICKS_PER_SECOND));
    out.insert("TICKS_PER_MINUTE".into(), v(TICKS_PER_MINUTE));
    out.insert("MAP_WIDTH".into(), v(MAP_WIDTH));
    out.insert("MAP_HEIGHT".into(), v(MAP_HEIGHT));
    out.insert("INPUT_BUFFER_CYCLES".into(), v(INPUT_BUFFER_CYCLES));
    out.insert("MODELS".into(), v(MAIN_MODELS));
    out.insert("STARTING_MODELS".into(), v(STARTING_MODELS));
    out.insert("BELT_TIERS".into(), v(BELT_TIERS));
    out.insert("POWER_LINE_TIERS".into(), v(POWER_LINE_TIERS));
    out.insert("COMPUTE_LINE_TIERS".into(), v(COMPUTE_LINE_TIERS));
    out.insert("RESEARCH".into(), v(MAIN_RESEARCH));
    out.insert("PRODUCTS".into(), v(PRODUCTS));
    out.insert("STARTING_ROUND".into(), v(STARTING_ROUND));
    out.insert("MILESTONES".into(), v(MILESTONES));
    out.insert("UPGRADES".into(), v(UPGRADES.iter().filter(|u| !matches!(u.effect, UpgradeEffect::Area { .. })).collect::<Vec<_>>()));
    out.insert("FUTURE_ROUNDS".into(), v(FUTURE_ROUNDS));
    out.insert("HUMANS".into(), v(HUMANS));
    out.insert("DEVELOPER_KINDS".into(), v(DEVELOPER_KINDS));
    out.insert("DEVELOPERS".into(), v(developers));
    out.insert("BUGS".into(), v(BUGS));
    out.insert("HUMAN_NAMES".into(), v(HUMAN_NAMES));
    out.insert("LADDERS".into(), v(LADDERS));
    out.insert("NARRATOR_VOICES".into(), v(NARRATOR_VOICES));
    out.insert("TUTORIAL".into(), v(TUTORIAL));
    out.insert("TUTORIAL_SKIPPED".into(), v(TUTORIAL_SKIPPED));
    out.insert("FAKE_GREEN_NARRATION".into(), v(FAKE_GREEN_NARRATION));
    out.insert("VERBOSE_NARRATION".into(), v(VERBOSE_NARRATION));
    out.insert("STALL_TIPS".into(), v(tips));
    out.insert("FAKE_GREEN_TIP".into(), v(FAKE_GREEN_TIP));
    out.insert("PIECES".into(), v(pieces));
    out.insert("BLUEPRINT_WIDTH".into(), v(BLUEPRINT_WIDTH));
    out.insert("BLUEPRINT_HEIGHT".into(), v(BLUEPRINT_HEIGHT));
    out.insert("BLUEPRINT_TUNING".into(), v(BLUEPRINT_TUNING));
    out.insert("DEFAULT_BLUEPRINT".into(), v(DEFAULT_BLUEPRINT));
    out.insert("STALL_ALERT_TICKS".into(), v(alerts));
    out.insert("UNDO_LIMIT".into(), v(UNDO_LIMIT));
    out.insert("BUILDINGS".into(), v(buildings));
    out.insert("CONNECTIONS".into(), v(json!({ "belt": BELT_CONNECTION, "powerLine": POWER_LINE_CONNECTION, "computeLine": COMPUTE_LINE_CONNECTION })));
    out.insert("VALUATION".into(), v(VALUATION));
    out.insert("CASH".into(), v(CASH));
    out.insert("HISTORY".into(), v(HISTORY));
    out.insert("REMARKS".into(), v(REMARKS));
    out.insert("BASIC_LINE".into(), v(BASIC_LINE));
    out.insert("GARAGE_LINE".into(), v(GARAGE_LINE));
    out.insert("SERIES_A_LINE".into(), v(SERIES_A_LINE));
    out.insert("PLACEABLE".into(), v(PLACEABLE.iter().filter(|t| !t.machine().is_some_and(since_the_freeze)).collect::<Vec<_>>()));
    out.insert("LINE_TYPES".into(), v(LINE_TYPES));
    out.insert("DX".into(), v(DX));
    out.insert("DY".into(), v(DY));
    Value::Object(out)
}
