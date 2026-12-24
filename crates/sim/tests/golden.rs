//! Golden trace: states, events and views at checkpoints of scripted games (tests/golden/*.json).
//! They were first written by the TypeScript sim before it was retired, so the port reproduced it
//! number for number. Now they guard against unintended changes: after a deliberate rule or
//! balance change, rewrite them with `UPDATE_GOLDEN=1 cargo test -p autonation-sim --test golden`
//! and review the diff.

use std::fs;
use std::path::Path;

use autonation_sim::links::link_of;
use autonation_sim::config::ConnectionType;
use autonation_sim::inspect::*;
use autonation_sim::rates::{max_rates, slowest_link};
use autonation_sim::scenarios::{
    BasicLineOptions, GarageLineOptions, basic_line, big_factory, garage_line, series_a_line,
};
use autonation_sim::tutorial::all_types;
use autonation_sim::{Action, CreateOptions, Entity, LineType, Sim};
use serde_json::{Value, json};

fn start(s: &Value) -> Sim {
    let opts = &s["opts"];
    match s["kind"].as_str().unwrap() {
        "basicLine" => basic_line(&BasicLineOptions {
            seed: opts["seed"].as_u64().map(|v| v as u32),
            coder_model: opts["coderModel"].as_str().map(str::to_string),
            reviewer: opts["reviewer"].as_bool(),
            reviewer_model: opts["reviewerModel"].as_str().map(str::to_string),
            unlock: opts["unlock"]
                .as_array()
                .map(|a| a.iter().map(|v| v.as_str().unwrap().to_string()).collect())
                .unwrap_or_default(),
        }),
        "garageLine" => garage_line(&GarageLineOptions {
            seed: opts["seed"].as_u64().map(|v| v as u32),
            trash: opts["trash"].as_bool(),
            ..Default::default()
        }),
        "seriesALine" => series_a_line(s["seed"].as_u64().unwrap_or(42) as u32),
        "bigFactory" => big_factory(
            s["seed"].as_u64().unwrap() as u32,
            s["copies"].as_i64().unwrap() as i32,
        ),
        "create" => Sim::create(
            s["seed"].as_u64().unwrap() as u32,
            CreateOptions {
                tutorial: s["tutorial"].as_bool().unwrap_or(false),
                campaign: s["campaign"].as_bool().unwrap_or(false),
                campus: false,
            },
        ),
        other => panic!("unknown start {other}"),
    }
}

fn views(sim: &mut Sim) -> Value {
    let w = sim.world();
    let machines: Vec<_> = w
        .state
        .entities
        .values()
        .filter_map(|e| e.as_machine().cloned())
        .collect();
    let lines: Vec<_> = w
        .state
        .entities
        .values()
        .filter_map(|e| e.as_line().cloned())
        .take(2)
        .collect();
    let machine_views: Vec<Value> = machines
        .iter()
        .map(|m| {
            json!({
                "id": m.id,
                "describe": describe_machine(w, m.id),
                "status": machine_status(w, m.id),
                "ports": describe_ports(w, m),
                "ladder": ladder_view(w, m.id),
                "io": machine_io(w, m.id),
                "maxRates": max_rates(&Entity::Machine(m.clone()), Some(&w.state.blueprints)),
                "speed": w.speed_of(m.id),
            })
        })
        .collect();
    let networks: Vec<Value> = LineType::ALL
        .iter()
        .map(|&k| {
            let nets = w.networks(k).to_vec();
            Value::Array(
                nets.iter()
                    .map(|n| json!({ "net": n, "usage": network_usage(w, n) }))
                    .collect(),
            )
        })
        .collect();
    let blueprints = w.state.blueprints.clone();
    let v = json!({
        "machines": machine_views,
        "lineCapacity": lines.iter().map(line_capacity).collect::<Vec<_>>(),
        "networks": networks,
        "fundingRounds": funding_rounds(w),
        "currentRound": current_round(w),
        "designer": model_designer(w, "1.0"),
        "tutorial": tutorial_view(w),
        "tip": active_tip(w),
        "company": company_view(w),
        "cash": cash_view(w),
        "growth": growth_view(w),
        "benchmarks": benchmarks(w),
        "research": research_view(w),
        "workforce": workforce(w),
        "slowest": slowest_link(w),
        "buildingTypes": all_types().into_iter().filter(|t| link_of(*t).is_none()).map(|t| describe_building_type(t, Some("1.0"), Some(&blueprints), 0)).collect::<Vec<_>>(),
    });
    let mut v = v;
    let o = v.as_object_mut().unwrap();
    o.insert("milestoneProgress".into(), json!(sim.milestone_progress()));
    o.insert("availableResearch".into(), json!(sim.available_research()));
    o.insert("buildable".into(), json!(sim.buildable_types()));
    o.insert("undoDepth".into(), json!(sim.undo_depth()));
    let w = sim.world();
    let conns = [
        ConnectionType::Belt,
        ConnectionType::PowerLine,
        ConnectionType::ComputeLine,
    ];
    let tiers: Vec<_> = conns.iter().map(|c| connection_tiers(w, *c)).collect();
    o.insert("tiers".into(), json!(tiers));
    let tier_types: Vec<_> = conns
        .iter()
        .flat_map(|c| {
            [1, 2, 5].map(|t| {
                describe_building_type(c.entity_type(), Some("1.0"), Some(&w.state.blueprints), t)
            })
        })
        .collect();
    o.insert("tierTypes".into(), json!(tier_types));
    v
}

/// JSON equality where numbers compare by value (5 and 5.0 are equal) and key order doesn't matter.
fn diff(path: &str, want: &Value, got: &Value, out: &mut Vec<String>) {
    if out.len() > 20 {
        return;
    }
    match (want, got) {
        (Value::Number(a), Value::Number(b)) => {
            let (a, b) = (a.as_f64().unwrap(), b.as_f64().unwrap());
            if a != b && !(a.is_nan() && b.is_nan()) {
                out.push(format!("{path}: want {a}, got {b}"));
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            for (k, va) in a {
                match b.get(k) {
                    Some(vb) => diff(&format!("{path}.{k}"), va, vb, out),
                    None => out.push(format!("{path}.{k}: missing (want {va})")),
                }
            }
            for k in b.keys() {
                if !a.contains_key(k) {
                    out.push(format!("{path}.{k}: unexpected (got {})", b[k]));
                }
            }
        }
        (Value::Array(a), Value::Array(b)) => {
            if a.len() != b.len() {
                out.push(format!("{path}: want {} items, got {}", a.len(), b.len()));
            }
            for (i, (va, vb)) in a.iter().zip(b).enumerate() {
                diff(&format!("{path}[{i}]"), va, vb, out);
            }
        }
        _ => {
            if want != got {
                out.push(format!("{path}: want {want}, got {got}"));
            }
        }
    }
}

fn check(name: &str) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(format!("{name}.json"));
    let mut fixture: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    let update = std::env::var_os("UPDATE_GOLDEN").is_some();
    let mut written = vec![];
    let mut sim = start(&fixture["start"]);
    let mut snapshots = fixture["snapshots"].as_array().unwrap().iter();
    let mut events = vec![];
    for op in fixture["ops"].as_array().unwrap() {
        if let Some(a) = op.get("queue") {
            let action: Action = serde_json::from_value(a.clone())
                .unwrap_or_else(|e| panic!("{name}: action {a}: {e}"));
            sim.queue(action);
        } else if let Some(n) = op.get("run") {
            events.extend(sim.run(n.as_u64().unwrap() as u32));
        } else if op.get("apply").is_some() {
            events.extend(sim.apply_pending());
        } else {
            let want = snapshots.next().unwrap();
            let tick = sim.state().tick;
            if update {
                written.push(json!({
                    "tick": tick,
                    "state": serde_json::to_value(sim.state()).unwrap(),
                    "events": serde_json::to_value(&events).unwrap(),
                    "views": views(&mut sim),
                }));
                events.clear();
                continue;
            }
            let mut problems = vec![];
            diff(
                "state",
                &want["state"],
                &serde_json::to_value(sim.state()).unwrap(),
                &mut problems,
            );
            diff(
                "events",
                &want["events"],
                &serde_json::to_value(&events).unwrap(),
                &mut problems,
            );
            diff("views", &want["views"], &views(&mut sim), &mut problems);
            assert!(
                problems.is_empty(),
                "{name} at tick {tick}:\n{}",
                problems.join("\n")
            );
            events.clear();
        }
    }
    if update {
        fixture["snapshots"] = Value::Array(written);
        fs::write(&path, serde_json::to_string(&fixture).unwrap()).unwrap();
    }
}

macro_rules! golden {
    ($($fn:ident => $name:literal),* $(,)?) => {
        $(#[test] fn $fn() { check($name); })*
    };
}

golden! {
    basic => "basic",
    basic_2_0 => "basic-2.0",
    no_reviewer => "no-reviewer",
    garage => "garage",
    garage_no_trash => "garage-no-trash",
    series_a => "series-a",
    big => "big",
    campaign => "campaign",
    progression => "progression",
    build => "build",
    tiers => "tiers",
    campaign_tiers => "campaign-tiers",
}
