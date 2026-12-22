//! Inside the agent: model blueprints (Design doc: "Inside the agent").
//!
//! A blueprint is a small grid of inference pieces and cables. As with power and compute lines on
//! the map, touching cables form one link and every piece beside a link joins it; pieces that only
//! touch each other are not connected. Every agent running a model uses that model's applied
//! blueprint; the player edits a draft and applies it once it works. The blueprint changes speed,
//! power and compute, never the defect rate.

use serde::Serialize;

use crate::config::{
    AgentStats, BLUEPRINT_HEIGHT, BLUEPRINT_TUNING as T, BLUEPRINT_WIDTH, DEFAULT_BLUEPRINT,
    MILESTONES, PIECES, PieceType, PlacedPiece, piece,
};
use crate::grid::js_round;
use crate::types::{BlueprintSource, GameState, ModelBlueprint};

#[derive(Clone, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BlueprintCheck {
    /// every required piece is there and connected: agents can run it
    pub valid: bool,
    /// what stops it from working
    pub errors: Vec<String>,
    /// pieces that are placed but do nothing
    pub notes: Vec<String>,
    /// prefill pieces working in parallel
    pub prefill_lanes: usize,
    pub kv_cache: bool,
    pub draft_model: bool,
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
pub struct BlueprintEffect {
    /// multiplier on the model's cycle ticks
    pub cycle: f64,
    /// multiplier on the model's compute
    pub compute: f64,
    /// MW added on top of the model's power
    pub power: f64,
}

const NEUTRAL: BlueprintEffect = BlueprintEffect {
    cycle: 1.0,
    compute: 1.0,
    power: 0.0,
};

pub fn in_blueprint(x: i32, y: i32) -> bool {
    x >= 0 && y >= 0 && x < BLUEPRINT_WIDTH && y < BLUEPRINT_HEIGHT
}

fn touching(a: &PlacedPiece, b: &PlacedPiece) -> bool {
    (a.x - b.x).abs() + (a.y - b.y).abs() == 1
}

/// For each piece (not cable), by index into `pieces`, the cable links it sits beside.
fn cable_links(pieces: &[PlacedPiece]) -> Vec<(usize, Vec<usize>)> {
    let cables: Vec<usize> = (0..pieces.len())
        .filter(|&i| pieces[i].piece == PieceType::Cable)
        .collect();
    let mut link: Vec<Option<usize>> = vec![None; pieces.len()];
    let mut next = 0;
    for &c in &cables {
        if link[c].is_some() {
            continue;
        }
        let id = next;
        next += 1;
        let mut queue = std::collections::VecDeque::from([c]);
        link[c] = Some(id);
        while let Some(a) = queue.pop_front() {
            for &b in &cables {
                if link[b].is_none() && touching(&pieces[a], &pieces[b]) {
                    link[b] = Some(id);
                    queue.push_back(b);
                }
            }
        }
    }
    let mut out = vec![];
    for (i, p) in pieces.iter().enumerate() {
        if p.piece == PieceType::Cable {
            continue;
        }
        let mut set: Vec<usize> = vec![];
        for &c in &cables {
            if touching(&pieces[c], p) {
                let l = link[c].unwrap();
                if !set.contains(&l) {
                    set.push(l);
                }
            }
        }
        out.push((i, set));
    }
    out
}

/// Whether a layout works, and what each optional piece contributes.
pub fn check_blueprint(pieces: &[PlacedPiece]) -> BlueprintCheck {
    let mut errors: Vec<String> = vec![];
    let mut notes: Vec<String> = vec![];
    let links = cable_links(pieces);
    // `parts` are indices into `links` (non-cable pieces, in placement order).
    let parts: Vec<usize> = (0..links.len()).collect();
    let kind = |p: usize| pieces[links[p].0].piece;
    let of = |t: PieceType| {
        parts
            .iter()
            .copied()
            .filter(|&p| kind(p) == t)
            .collect::<Vec<_>>()
    };
    for (t, def) in PIECES {
        if def.required && of(*t).is_empty() {
            errors.push(format!("Needs a {}.", def.name.to_lowercase()));
        }
    }
    let linked = |a: usize, b: usize| links[a].1.iter().any(|l| links[b].1.contains(l));

    // Everything cabled to the tokenizer, directly or through other pieces.
    let mut group: Vec<bool> = vec![false; parts.len()];
    if let Some(&start) = of(PieceType::Tokenizer).first() {
        let mut queue = std::collections::VecDeque::from([start]);
        group[start] = true;
        while let Some(p) = queue.pop_front() {
            for &q in &parts {
                if !group[q] && linked(p, q) {
                    group[q] = true;
                    queue.push_back(q);
                }
            }
        }
    }
    let cabled = |a: PieceType, b: PieceType| {
        parts.iter().any(|&p| {
            kind(p) == a
                && group[p]
                && parts
                    .iter()
                    .any(|&q| kind(q) == b && group[q] && linked(p, q))
        })
    };

    if errors.is_empty() {
        if !cabled(PieceType::Tokenizer, PieceType::Prefill) {
            errors.push("Cable the tokenizer to a prefill.".into());
        }
        if !cabled(PieceType::Decode, PieceType::Prefill) {
            errors
                .push("Cable the decode loop to a prefill that is cabled to the tokenizer.".into());
        }
        if !cabled(PieceType::Sampler, PieceType::Decode) {
            errors.push("Cable the sampler to the decode loop.".into());
        }
    }

    for &p in &parts {
        if !group[p] && kind(p) != PieceType::Tokenizer {
            notes.push(format!(
                "{} isn't cabled to the rest, so it does nothing.",
                piece(kind(p)).name
            ));
        }
    }
    let touch_unlinked = parts.iter().any(|&p| {
        parts
            .iter()
            .any(|&q| touching(&pieces[links[p].0], &pieces[links[q].0]) && !linked(p, q))
    });
    if touch_unlinked {
        notes.push(
            "Pieces that only touch each other are not connected: run a cable beside both.".into(),
        );
    }
    let kv_cache = cabled(PieceType::KvCache, PieceType::Decode);
    let draft_model = cabled(PieceType::DraftModel, PieceType::Decode);
    for (t, on) in [
        (PieceType::KvCache, kv_cache),
        (PieceType::DraftModel, draft_model),
    ] {
        if !on && of(t).iter().any(|&p| group[p]) {
            notes.push(format!(
                "{} must be cabled to the decode loop to help.",
                piece(t).name
            ));
        }
    }
    let prefill_lanes = of(PieceType::Prefill).iter().filter(|&&p| group[p]).count();
    let mut unique: Vec<String> = vec![];
    for n in notes {
        if !unique.contains(&n) {
            unique.push(n);
        }
    }
    BlueprintCheck {
        valid: errors.is_empty(),
        errors,
        notes: unique,
        prefill_lanes,
        kv_cache,
        draft_model,
    }
}

/// What a working layout does to an agent's numbers.
pub fn blueprint_effect(pieces: &[PlacedPiece]) -> BlueprintEffect {
    let c = check_blueprint(pieces);
    if !c.valid {
        return NEUTRAL;
    }
    let lanes = c.prefill_lanes.max(1) as f64;
    let decode = (if c.kv_cache { T.kv_cache_decode } else { 1.0 })
        * (if c.draft_model {
            T.draft_model_decode
        } else {
            1.0
        });
    BlueprintEffect {
        cycle: T.prefill_share / lanes + T.decode_share * decode,
        compute: (1.0 + T.extra_prefill_compute * (lanes - 1.0))
            * (if c.draft_model {
                1.0 + T.draft_model_compute
            } else {
                1.0
            }),
        power: if c.kv_cache { T.kv_cache_power } else { 0.0 },
    }
}

/// The blueprint agents of `model` run: the applied one, or the default.
pub fn applied_blueprint(src: BlueprintSource, model: &str) -> Vec<PlacedPiece> {
    src.and_then(|b| b.get(model))
        .map(|bp| bp.applied.clone())
        .unwrap_or_else(|| DEFAULT_BLUEPRINT.to_vec())
}

/// What the blueprint agents of `model` run does to their numbers. Asked for every agent on every
/// tick, so the default one is worked out once.
pub fn applied_effect(src: BlueprintSource, model: &str) -> BlueprintEffect {
    static DEFAULT: std::sync::OnceLock<BlueprintEffect> = std::sync::OnceLock::new();
    match src.and_then(|b| b.get(model)) {
        Some(bp) => blueprint_effect(&bp.applied),
        None => *DEFAULT.get_or_init(|| blueprint_effect(DEFAULT_BLUEPRINT)),
    }
}

/// The draft the player is editing for `model`.
pub fn draft_blueprint(src: BlueprintSource, model: &str) -> Vec<PlacedPiece> {
    match src.and_then(|b| b.get(model)) {
        Some(bp) => bp.draft.clone().unwrap_or_else(|| bp.applied.clone()),
        None => DEFAULT_BLUEPRINT.to_vec(),
    }
}

/// An agent's spec-sheet numbers after its model's blueprint.
pub fn with_blueprint(stats: AgentStats, effect: BlueprintEffect) -> AgentStats {
    AgentStats {
        cycle_ticks: js_round(stats.cycle_ticks * effect.cycle).max(1.0),
        compute: js_round(stats.compute * effect.compute),
        power: stats.power + effect.power,
    }
}

pub fn model_designer_unlocked(state: &GameState) -> bool {
    MILESTONES
        .iter()
        .any(|m| m.unlocks_model_designer && state.milestone_reached(m.index))
}

/// The editable record for `model`, created on first edit from what agents run now.
pub fn editable_blueprint<'a>(state: &'a mut GameState, model: &str) -> &'a mut ModelBlueprint {
    let bp = state
        .blueprints
        .entry(model.to_string())
        .or_insert_with(|| ModelBlueprint {
            applied: DEFAULT_BLUEPRINT.to_vec(),
            draft: None,
        });
    if bp.draft.is_none() {
        bp.draft = Some(bp.applied.clone());
    }
    bp
}
