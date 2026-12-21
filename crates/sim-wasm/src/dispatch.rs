//! The JSON API behind the bindings: a name and a JSON array of arguments in, JSON out. Kept free
//! of wasm-bindgen so it is tested natively.

use autonation_sim::blueprint::{blueprint_effect, check_blueprint, model_designer_unlocked};
use autonation_sim::cash::{money, price_of};
use autonation_sim::company::{feature_value, hype_multiple};
use autonation_sim::config::{ConnectionType, PlacedPiece};
use autonation_sim::entities::{
    compute_demand, crew_of_m, cycle_ticks, has_human, input_capacity, input_per_cycle, power_demand,
};
use autonation_sim::humans::{human_name, ladder_position};
use autonation_sim::inspect::*;
use autonation_sim::ports::ports_of;
use autonation_sim::rates::{max_rates, slowest_link};
use autonation_sim::scenarios::{
    basic_line, basic_line_actions, big_factory, garage_line, garage_line_actions, series_a_line,
    series_a_line_actions, BasicLineOptions, GarageLineOptions,
};
use autonation_sim::tutorial::{finished_tutorial, is_unlocked, new_tutorial, unlocked_types};
use autonation_sim::upgrades::{best_tier, bug_storage, owns_upgrade, tier_open, trash_takes_bugs, upgrade_speed, upgrade_supply};
use autonation_sim::{
    create_state, BlueprintSource, Entity, EntityType, GameState, Layer, LineType, MachineEntity, MachineType, Sim,
};
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::{json, Value};

type R = Result<String, String>;

fn out<T: Serialize>(t: T) -> R {
    serde_json::to_string(&t).map_err(|e| e.to_string())
}

fn args(json: &str) -> Result<Vec<Value>, String> {
    let v: Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    match v {
        Value::Array(a) => Ok(a),
        Value::Null => Ok(vec![]),
        other => Ok(vec![other]),
    }
}

fn arg<T: DeserializeOwned>(a: &[Value], i: usize) -> Result<T, String> {
    serde_json::from_value(a.get(i).cloned().unwrap_or(Value::Null)).map_err(|e| format!("argument {i}: {e}"))
}

fn opt<T: DeserializeOwned>(a: &[Value], i: usize) -> Result<Option<T>, String> {
    match a.get(i) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => serde_json::from_value(v.clone()).map(Some).map_err(|e| format!("argument {i}: {e}")),
    }
}

/// `over` laid on top of `base`, key by key, recursively for objects.
fn merge(base: Value, over: &Value) -> Value {
    match (base, over) {
        (Value::Object(mut b), Value::Object(o)) => {
            for (k, v) in o {
                if v.is_null() && !b.get(k).is_some_and(Value::is_null) && b.contains_key(k) {
                    // explicit null over a required field: keep it null only where null is valid
                    b.insert(k.clone(), v.clone());
                    continue;
                }
                let merged = match b.remove(k) {
                    Some(bv) if bv.is_object() && v.is_object() => merge(bv, v),
                    _ => v.clone(),
                };
                b.insert(k.clone(), merged);
            }
            Value::Object(b)
        }
        (_, o) => o.clone(),
    }
}

fn default_state() -> Value {
    serde_json::to_value(create_state(0, 64, 64)).unwrap()
}

/// A state, with any field it lacks taken from a fresh game (so partial objects work).
pub fn parse_state(json: &str) -> Result<GameState, String> {
    let v: Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    state_of(&v)
}

fn state_of(v: &Value) -> Result<GameState, String> {
    serde_json::from_value(merge(default_state(), v)).map_err(|e| format!("state: {e}"))
}

/// The blueprints of a blueprint source (a state, or anything with `blueprints`), or None.
fn blueprints(a: &[Value], i: usize) -> Result<Option<GameState>, String> {
    match a.get(i) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => {
            let bp = v.get("blueprints").cloned().unwrap_or(json!({}));
            Ok(Some(state_of(&json!({ "blueprints": bp }))?))
        }
    }
}

fn src_of(s: &Option<GameState>) -> BlueprintSource<'_> {
    s.as_ref().map(|s| &s.blueprints)
}

/// A machine, with any field it lacks taken from a fresh one of its type.
fn machine_of(v: &Value) -> Result<MachineEntity, String> {
    let ty: MachineType = serde_json::from_value(v.get("type").cloned().unwrap_or(Value::Null))
        .map_err(|e| format!("machine type: {e}"))?;
    let base = serde_json::to_value(MachineEntity::stand_in(ty, None)).unwrap();
    let mut m: MachineEntity = serde_json::from_value(merge(base, v)).map_err(|e| format!("machine: {e}"))?;
    if v.get("model").is_none_or(Value::is_null) {
        m.model = None;
    }
    Ok(m)
}

/// Any entity, with missing fields filled in.
fn entity_of(v: &Value) -> Result<Entity, String> {
    match v.get("type").and_then(Value::as_str) {
        Some("belt") => {
            let base = json!({ "id": 0, "type": "belt", "x": 0, "y": 0, "dir": 1, "tier": 0, "item": null, "progress": 0 });
            serde_json::from_value(merge(base, v)).map_err(|e| e.to_string())
        }
        Some("powerLine") | Some("computeLine") => {
            let base = json!({ "id": 0, "x": 0, "y": 0, "dir": 1, "tier": 0 });
            serde_json::from_value(merge(base, v)).map_err(|e| e.to_string())
        }
        _ => machine_of(v).map(Entity::Machine),
    }
}

fn layer_of(v: Option<&Value>) -> Layer {
    match v.and_then(Value::as_str) {
        Some("powerLine") => Layer::PowerLine,
        Some("computeLine") => Layer::ComputeLine,
        _ => Layer::Building,
    }
}

/// A sample line, by name, with its options object.
pub fn scenario(name: &str, opts: &str) -> Result<Sim, String> {
    let o: Value = serde_json::from_str(opts).unwrap_or(Value::Null);
    let seed = o.get("seed").and_then(Value::as_u64).map(|s| s as u32);
    Ok(match name {
        "basicLine" => basic_line(&basic_opts(&o)),
        "garageLine" => garage_line(&garage_opts(&o)),
        "seriesALine" => series_a_line(seed.unwrap_or(42)),
        "bigFactory" => big_factory(seed.unwrap_or(1), o.get("copies").and_then(Value::as_i64).unwrap_or(5) as i32),
        other => return Err(format!("unknown scenario {other}")),
    })
}

fn basic_opts(o: &Value) -> BasicLineOptions {
    BasicLineOptions {
        seed: o.get("seed").and_then(Value::as_u64).map(|s| s as u32),
        coder_model: o.get("coderModel").and_then(Value::as_str).map(str::to_string),
        reviewer: o.get("reviewer").and_then(Value::as_bool),
        reviewer_model: o.get("reviewerModel").and_then(Value::as_str).map(str::to_string),
        unlock: o
            .get("unlock")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
            .unwrap_or_default(),
    }
}

fn garage_opts(o: &Value) -> GarageLineOptions {
    GarageLineOptions {
        seed: o.get("seed").and_then(Value::as_u64).map(|s| s as u32),
        bug_bash: o.get("bugBash").and_then(Value::as_bool),
    }
}

/// An entity id argument; None for ids no entity can have (negative, fractional).
fn id_arg(a: &[Value], i: usize) -> Result<Option<u32>, String> {
    let n: f64 = arg(a, i)?;
    Ok((n >= 0.0 && n.fract() == 0.0 && n <= u32::MAX as f64).then_some(n as u32))
}

/// Queries and views of one game.
pub fn call_sim(sim: &mut Sim, name: &str, args_json: &str) -> R {
    let a = args(args_json)?;
    match name {
        "entityAt" => {
            let (x, y): (i32, i32) = (arg(&a, 0)?, arg(&a, 1)?);
            let layer = layer_of(a.get(2));
            out(sim.entity_at(x, y, layer).map(Entity::id))
        }
        "networks" => out(sim.networks(arg::<LineType>(&a, 0)?)),
        "networkOf" => out(sim.network_of(arg(&a, 0)?, arg(&a, 1)?)),
        "lineNetworkAt" => out(sim.line_network_at(arg(&a, 0)?, arg(&a, 1)?, arg(&a, 2)?)),
        "computeNetworkAt" => out(sim.compute_network_at(arg(&a, 0)?, arg(&a, 1)?)),
        "machineSpeed" => out(sim.machine_speed(arg(&a, 0)?)),
        "canPlace" => {
            let ty: EntityType = arg(&a, 0)?;
            out(match sim.can_place(ty, arg(&a, 1)?, arg(&a, 2)?) {
                Ok(()) => json!({ "ok": true }),
                Err(reason) => json!({ "ok": false, "reason": reason }),
            })
        }
        "entitiesInRect" => out(sim.entities_in_rect(arg(&a, 0)?, arg(&a, 1)?, arg(&a, 2)?, arg(&a, 3)?)),
        "canMove" => out(sim.can_move(arg(&a, 0)?, arg(&a, 1)?, arg(&a, 2)?, arg(&a, 3)?, arg(&a, 4)?, arg(&a, 5)?)),
        "previewMove" => out(sim.preview_move(arg(&a, 0)?, arg(&a, 1)?, arg(&a, 2)?, arg(&a, 3)?, arg(&a, 4)?, arg(&a, 5)?)),
        "undoDepth" => out(sim.undo_depth()),
        "buildableTypes" => out(sim.buildable_types()),
        "newestModel" => out(sim.newest_model()),
        "milestoneProgress" => out(sim.milestone_progress()),
        "availableResearch" => out(sim.available_research()),
        "isComplete" => out(sim.is_complete()),
        _ => {
            let w = sim.world();
            match name {
                "describeMachine" => out(id_arg(&a, 0)?.and_then(|id| describe_machine(w, id))),
                "machineStatus" => out(id_arg(&a, 0)?.and_then(|id| machine_status(w, id))),
                "describePorts" => {
                    let m = machine_of(&a[0])?;
                    out(describe_ports(w, &m))
                }
                "ladderView" => out(id_arg(&a, 0)?.and_then(|id| ladder_view(w, id))),
                "machineIo" => out(id_arg(&a, 0)?.and_then(|id| machine_io(w, id))),
                "networkUsage" => {
                    let net = a.first().ok_or("networkUsage needs a network")?;
                    let kind: LineType = serde_json::from_value(net["kind"].clone()).map_err(|e| e.to_string())?;
                    let index = net["index"].as_u64().ok_or("network index")? as usize;
                    let info = w.networks(kind).get(index).cloned().ok_or("no such network")?;
                    out(network_usage(w, &info))
                }
                "fundingRounds" => out(funding_rounds(w)),
                "currentRound" => out(current_round(w)),
                "modelDesigner" => out(model_designer(w, &arg::<String>(&a, 0)?)),
                "tutorialView" => out(tutorial_view(w)),
                "activeTip" => out(active_tip(w)),
                "companyView" => out(company_view(w)),
                "cashView" => out(cash_view(w)),
                "growthView" => out(growth_view(w)),
                "benchmarks" => out(benchmarks(w)),
                "researchView" => out(research_view(w)),
                "workforce" => out(workforce(w)),
                "slowestLink" => out(slowest_link(w)),
                "connectionTiers" => out(connection_tiers(w, arg::<ConnectionType>(&a, 0)?)),
                other => Err(format!("unknown sim call {other}")),
            }
        }
    }
}

/// Queries that need no game, or only a (possibly partial) state.
pub fn call_static(name: &str, args_json: &str) -> R {
    let a = args(args_json)?;
    let state = |i: usize| -> Result<GameState, String> { state_of(a.get(i).unwrap_or(&Value::Null)) };
    match name {
        "createState" => {
            let seed = arg::<f64>(&a, 0)? as i64 as u32;
            let w = opt::<i32>(&a, 1)?.unwrap_or(64);
            let h = opt::<i32>(&a, 2)?.unwrap_or(64);
            out(create_state(seed, w, h))
        }
        "newTutorial" => out(new_tutorial()),
        "finishedTutorial" => out(finished_tutorial()),
        "cycleTicks" => out(cycle_ticks(&machine_of(&a[0])?, src_of(&blueprints(&a, 1)?))),
        "powerDemand" => out(power_demand(&machine_of(&a[0])?, src_of(&blueprints(&a, 1)?))),
        "computeDemand" => out(compute_demand(&machine_of(&a[0])?, src_of(&blueprints(&a, 1)?))),
        "inputPerCycle" => out(input_per_cycle(&machine_of(&a[0])?)),
        "inputCapacity" => out(input_capacity(&machine_of(&a[0])?)),
        "maxRates" => out(max_rates(&entity_of(&a[0])?, src_of(&blueprints(&a, 1)?))),
        "describeBuildingType" => {
            let bp = blueprints(&a, 2)?;
            let model: Option<String> = opt(&a, 1)?;
            out(describe_building_type(arg(&a, 0)?, model.as_deref(), src_of(&bp), opt::<usize>(&a, 3)?.unwrap_or(0)))
        }
        "buildingIo" => {
            let bp = blueprints(&a, 2)?;
            let model: Option<String> = opt(&a, 1)?;
            out(building_io(arg(&a, 0)?, model.as_deref(), src_of(&bp)))
        }
        "checkBlueprint" => out(check_blueprint(&arg::<Vec<PlacedPiece>>(&a, 0)?)),
        "blueprintEffect" => out(blueprint_effect(&arg::<Vec<PlacedPiece>>(&a, 0)?)),
        "portsOf" => {
            let m = machine_of(&a[0])?;
            out(ports_of(m.ty, m.x, m.y, m.dir))
        }
        "crewOf" => out(crew_of_m(&machine_of(&a[0])?)),
        "hasHuman" => out(has_human(&machine_of(&a[0])?)),
        "ladderPosition" => {
            let m = machine_of(&a[0])?;
            out(ladder_position(m.ty, m.approver).map(|p| json!({ "ladder": p.ladder, "index": p.index })))
        }
        "humanName" => out(human_name(arg(&a, 0)?)),
        "featureValue" => out(feature_value(&state(0)?)),
        "hypeMultiple" => out(hype_multiple(&state(0)?)),
        "money" => out(money(arg(&a, 0)?)),
        "priceOf" => out(price_of(arg(&a, 0)?, opt::<usize>(&a, 1)?.unwrap_or(0))),
        "bestTier" => out(best_tier(&state(0)?, arg(&a, 1)?)),
        "tierOpen" => {
            let tier: f64 = arg(&a, 2)?;
            out(tier.fract() == 0.0 && (tier < 0.0 || tier_open(&state(0)?, arg(&a, 1)?, tier as usize)))
        }
        "bugStorage" => out(bug_storage(&state(0)?)),
        "upgradeSpeed" => out(upgrade_speed(&state(0)?, arg(&a, 1)?)),
        "upgradeSupply" => out(upgrade_supply(&state(0)?, arg(&a, 1)?)),
        "ownsUpgrade" => out(owns_upgrade(&state(0)?, &arg::<String>(&a, 1)?)),
        "trashTakesBugs" => out(trash_takes_bugs(&state(0)?)),
        "isUnlocked" => out(is_unlocked(&state(0)?, arg(&a, 1)?)),
        "unlockedTypes" => out(unlocked_types(&state(0)?)),
        "modelDesignerUnlocked" => out(model_designer_unlocked(&state(0)?)),
        "nextRandom" => {
            let mut s = create_state(0, 1, 1);
            s.rng = arg::<f64>(&a, 0)? as i64 as u32;
            let r = autonation_sim::rng::next_random(&mut s);
            out(json!([r, s.rng]))
        }
        "basicLineActions" => out(basic_line_actions(&basic_opts(a.first().unwrap_or(&Value::Null)))),
        "garageLineActions" => out(garage_line_actions(&garage_opts(a.first().unwrap_or(&Value::Null)))),
        "seriesALineActions" => out(series_a_line_actions()),
        other => Err(format!("unknown call {other}")),
    }
}

