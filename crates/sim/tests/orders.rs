//! The clients with a name: their orders, and the recipes that they teach.

use autonation_sim::clients::{ClientView, OrderStage, clients_view, has_learned, has_order, is_waiting};
use autonation_sim::config::{BUILDINGS, Level, MILESTONES, NAMED_CLIENTS, OrderGoal, TICKS_PER_MINUTE, building};
use autonation_sim::inspect::{recipes_of_type, recipes_view};
use autonation_sim::recipes::recipe_of;
use autonation_sim::sprints::finish_sprints;
use autonation_sim::stages::belts::ship;
use autonation_sim::stages::machines::{advance_cycle, produce};
use autonation_sim::upgrades::ready_to_pitch;
use autonation_sim::{Action, ActionKind, CreateOptions, EventLevel, Item, ItemKind, Layer, MachineType, Sim};

fn sandbox() -> Sim {
    Sim::create(1, CreateOptions::default())
}

fn campaign(rounds: u32) -> Sim {
    let mut sim = Sim::create(1, CreateOptions { tutorial: false, campaign: true, campus: false });
    sim.state_mut().company.cash = 1e9;
    sim.state_mut().milestones_reached = (1..=rounds).collect();
    finish_sprints(sim.state_mut());
    sim
}

/// What was refused.
fn act(sim: &mut Sim, action: ActionKind) -> Vec<String> {
    sim.queue(action);
    sim.apply_pending().into_iter().filter(|e| e.level == EventLevel::Warn).map(|e| e.text).collect()
}

fn take(sim: &mut Sim, client: &str) -> Vec<String> {
    act(sim, ActionKind::TakeOrder { client: client.into() })
}

fn learn(sim: &mut Sim, client: &str, recipe: &str) -> Vec<String> {
    act(sim, ActionKind::LearnRecipe { client: client.into(), recipe: recipe.into() })
}

fn view(sim: &mut Sim, id: &str) -> ClientView {
    clients_view(sim.world()).into_iter().find(|c| c.id == id).unwrap()
}

fn deliver(sim: &mut Sim, kind: ItemKind, n: usize) {
    for _ in 0..n {
        ship(sim.world(), kind);
    }
    sim.state_mut().tickets = 0.0;
    sim.run(20);
}

/// Serves a client the short way.
fn serve(sim: &mut Sim, id: &str) {
    assert!(take(sim, id).is_empty());
    sim.state_mut().orders.iter_mut().find(|o| o.client == id).unwrap().done = true;
}

/// A building at (10, 10) that faces east, set to a recipe, with somebody in it.
fn put(sim: &mut Sim, ty: MachineType, recipe: &str) -> u32 {
    assert!(act(sim, Action::place(ty, 10, 10, 1).kind).is_empty());
    if !recipe.is_empty() {
        assert!(act(sim, ActionKind::SetRecipe { x: 10, y: 10, recipe: recipe.into() }).is_empty(), "{recipe}");
        assert_eq!(recipe_of(sim.entity_at(10, 10, Layer::Building).unwrap().as_machine().unwrap()).unwrap().id, recipe);
    }
    if building(ty).posts.is_some() {
        let hired = [Level::Staff, Level::Junior].iter().any(|l| act(sim, ActionKind::Hire { x: 10, y: 10, level: *l }).is_empty());
        assert!(hired);
    }
    sim.entity_at(10, 10, Layer::Building).unwrap().id()
}

#[test]
fn ten_clients_ask_for_different_things_and_teach_twenty_recipes() {
    assert_eq!(NAMED_CLIENTS.len(), 10);
    let mut taught = vec![];
    for c in NAMED_CLIENTS {
        assert!(c.round <= MILESTONES.len() && c.pays > 0.0 && !c.asks.is_empty() && !c.done.is_empty(), "{}", c.id);
        assert!(NAMED_CLIENTS.iter().filter(|o| o.goal == c.goal).count() == 1, "{}", c.id);
        for (ty, id) in c.recipes {
            let r = building(ty).recipes.iter().find(|r| r.id == id).unwrap_or_else(|| panic!("{} has {id}", building(ty).name));
            assert!(!taught.contains(&id), "{id} is taught once");
            taught.push(id);
            // it is of use when it is learned
            assert!(building(ty).requires_milestone.unwrap_or(0) as usize <= c.round, "{id}");
            assert!(r.work.requires_milestone.unwrap_or(0) as usize <= c.round, "{id}");
        }
    }
    assert!(NAMED_CLIENTS.windows(2).all(|c| c[0].round <= c[1].round), "in the order they come");
    // a building starts with a recipe that nobody has to teach
    assert!(BUILDINGS.iter().filter(|b| !b.recipes.is_empty()).all(|b| NAMED_CLIENTS.iter().all(|c| c.recipes.iter().all(|r| r.1 != b.recipes[0].id))));
}

#[test]
fn clients_come_with_the_rounds_and_a_sandbox_has_none() {
    let mut sim = campaign(1);
    let known = |sim: &mut Sim| clients_view(sim.world()).iter().filter(|c| c.stage != OrderStage::Unknown).count();
    assert_eq!(known(&mut sim), 3);
    assert_eq!(view(&mut sim, "grandmas-crumbs").opens_at, Some("Series A"));
    assert!(!take(&mut sim, "grandmas-crumbs").is_empty());
    assert!(!take(&mut sim, "nobody").is_empty());
    assert!(sim.state().orders.is_empty());
    assert_eq!(known(&mut campaign(5)), 10);

    let mut sim = sandbox();
    assert!(clients_view(sim.world()).is_empty());
    assert!(!take(&mut sim, "hire-and-sons").is_empty());
    assert!(has_learned(sim.state(), MachineType::Office, "sharedCode"), "a sandbox knows them all");
}

#[test]
fn promptheus_pays_whoever_beats_it_with_a_late_model() {
    let mut sim = campaign(5);
    take(&mut sim, "promptheus");
    sim.run(20);
    assert_eq!(view(&mut sim, "promptheus").stage, OrderStage::Underway);
    let OrderGoal::Lead { from } = NAMED_CLIENTS[9].goal else { panic!() };
    let best = |model: &str| {
        let mut sim = campaign(5);
        take(&mut sim, "promptheus");
        sim.state_mut().company.leaderboard = Some(lead_with(model));
        sim.run(20);
        view(&mut sim, "promptheus").stage
    };
    assert_eq!(best(from), OrderStage::Teaching);
    assert_eq!(best("3.0"), OrderStage::Underway, "an old model that leads is not what they asked about");
}

fn lead_with(model: &str) -> autonation_sim::types::Leaderboard {
    serde_json::from_value(serde_json::json!({
        "bests": [{ "model": model, "tick": 1 }]
    }))
    .unwrap()
}

#[test]
fn a_client_teaches_one_recipe_and_the_next_one_knows_the_other() {
    let mut sim = campaign(1);
    let id = put(&mut sim, MachineType::Office, "writeCode");
    let ids = |sim: &mut Sim| recipes_view(sim.world(), id).unwrap().iter().map(|r| r.id).collect::<Vec<_>>();
    assert!(!ids(&mut sim).contains(&"sharedCode"));
    let refused = act(&mut sim, ActionKind::SetRecipe { x: 10, y: 10, recipe: "sharedCode".into() });
    assert!(refused[0].contains("client"), "{refused:?}");

    serve(&mut sim, "hire-and-sons");
    assert!(!learn(&mut sim, "hire-and-sons", "twoPager").is_empty(), "that is not theirs");
    assert!(learn(&mut sim, "hire-and-sons", "sharedCode").is_empty());
    assert!(!learn(&mut sim, "hire-and-sons", "darkMode").is_empty(), "one each");
    assert!(ids(&mut sim).contains(&"sharedCode"));
    assert!(act(&mut sim, ActionKind::SetRecipe { x: 10, y: 10, recipe: "sharedCode".into() }).is_empty());
    assert_eq!(recipe_of(sim.state().machine(id).unwrap()).unwrap().id, "sharedCode");
    let v = view(&mut sim, "hire-and-sons");
    assert_eq!((v.stage, v.learned), (OrderStage::Served, Some("Shared code")));
    // a building with nothing to choose yet doesn't ask
    assert!(recipes_of_type(sim.world(), MachineType::DesignStudio).is_empty());

    serve(&mut sim, "daily-grind");
    let offer: Vec<_> = view(&mut sim, "daily-grind").lessons.iter().map(|l| l.id).collect();
    assert_eq!(offer, ["twoPager", "designSystem", "darkMode"]);
    assert!(learn(&mut sim, "daily-grind", "darkMode").is_empty());
    serve(&mut sim, "sweat-equity");
    let offer: Vec<_> = view(&mut sim, "sweat-equity").lessons.iter().map(|l| l.id).collect();
    assert_eq!(offer, ["leanFeature", "bigRelease", "twoPager"], "the oldest that nobody taught");
}

// ---------------------------------------------------------------- what the recipes do

#[test]
fn a_shorter_report_and_less_review_of_papers() {
    let reports = |recipe| cycles(MachineType::EvalBench, recipe, 60).iter().filter(|k| **k == ItemKind::EvalReport).count();
    assert!(reports("shortReport") > reports(building(MachineType::EvalBench).recipes[0].id));
    let points = |recipe: &str| {
        let mut sim = sandbox();
        let id = put(&mut sim, MachineType::Office, recipe);
        let work = autonation_sim::entities::work(sim.state().machine(id).unwrap());
        let slot = work.input.unwrap();
        for _ in 0..slot.per_cycle as usize {
            let item = sim.world().new_item(slot.kind);
            sim.state_mut().machine_mut(id).unwrap().input.push(item);
        }
        sim.run(work.cycle_ticks as u32);
        (slot.per_cycle, sim.state().points)
    };
    assert_eq!((points("research"), points("preprint"), points("metaAnalysis")), ((1.0, 1.0), (1.0, 1.0), (3.0, 4.0)));
}

/// An order taken today counts what is delivered from today on.
#[test]
fn an_order_is_counted_from_the_day_it_is_taken_and_pays_from_the_day_it_is_done() {
    let mut sim = campaign(1);
    deliver(&mut sim, ItemKind::AiFeature, 5);
    assert_eq!(view(&mut sim, "daily-grind").stage, OrderStage::Offered);
    assert!(take(&mut sim, "daily-grind").is_empty());
    deliver(&mut sim, ItemKind::AiFeature, 39);
    let v = view(&mut sim, "daily-grind");
    assert_eq!((v.stage, v.count, v.target), (OrderStage::Underway, 39, 40));
    // taking it again changes nothing
    take(&mut sim, "daily-grind");
    assert_eq!(view(&mut sim, "daily-grind").count, 39);
    assert!(!learn(&mut sim, "daily-grind", "twoPager").is_empty());
    // it waits for as long as it takes
    sim.run(20 * TICKS_PER_MINUTE);
    deliver(&mut sim, ItemKind::AiFeature, 1);
    let v = view(&mut sim, "daily-grind");
    assert_eq!((v.stage, v.count), (OrderStage::Teaching, 40));

    let cash = sim.state().company.cash;
    sim.run(TICKS_PER_MINUTE as u32);
    assert!((sim.state().company.cash - cash - v.pays).abs() < 0.01);
    let mut loaded = Sim::deserialize(&sim.serialize()).unwrap();
    assert_eq!(clients_view(loaded.world()), clients_view(sim.world()));
}

#[test]
fn a_pace_is_what_was_delivered_in_the_last_minutes() {
    let mut sim = campaign(0);
    take(&mut sim, "hire-and-sons");
    deliver(&mut sim, ItemKind::Feature, 6);
    assert_eq!(view(&mut sim, "hire-and-sons").count, 6);
    sim.run(6 * TICKS_PER_MINUTE);
    assert_eq!(view(&mut sim, "hire-and-sons").count, 0, "that was too long ago");
    deliver(&mut sim, ItemKind::Feature, 5);
    sim.run(3 * TICKS_PER_MINUTE);
    deliver(&mut sim, ItemKind::Feature, 3);
    assert_eq!(view(&mut sim, "hire-and-sons").stage, OrderStage::Teaching);
}

#[test]
fn a_client_who_wants_no_people_counts_nothing_while_there_are_any_and_forgets_nothing() {
    let mut sim = campaign(3);
    take(&mut sim, "paws-for-thought");
    deliver(&mut sim, ItemKind::Platform, 5);
    assert_eq!(view(&mut sim, "paws-for-thought").count, 5);
    put(&mut sim, MachineType::SeniorDesk, "");
    deliver(&mut sim, ItemKind::Platform, 5);
    assert_eq!(view(&mut sim, "paws-for-thought").count, 5);
    act(&mut sim, ActionKind::Remove { x: 10, y: 10, layer: None });
    deliver(&mut sim, ItemKind::Platform, 15);
    assert_eq!(view(&mut sim, "paws-for-thought").stage, OrderStage::Teaching);
}

#[test]
fn a_review_counts_when_an_agent_wrote_the_block() {
    let mut sim = campaign(2);
    take(&mut sim, "first-savings");
    let id = put(&mut sim, MachineType::SeniorDesk, "");
    for by in [None, Some("1.0"), Some("1.0")] {
        let item = sim.world().new_item(ItemKind::Code);
        sim.state_mut().machine_mut(id).unwrap().input.push(Item { model: by.map(str::to_string), ..item });
        sim.run(400);
        sim.state_mut().machine_mut(id).unwrap().output.clear();
    }
    assert_eq!(view(&mut sim, "first-savings").count, 2);
}

/// What `n` cycles make of the inputs of a cycle. Everything has power and compute.
fn cycles(ty: MachineType, recipe: &str, n: usize) -> Vec<ItemKind> {
    let mut sim = sandbox();
    let id = put(&mut sim, ty, recipe);
    let work = autonation_sim::entities::work(sim.state().machine(id).unwrap());
    let mut made = vec![];
    for _ in 0..n {
        let mut inputs = vec![];
        for slot in work.input.iter().chain(work.more_inputs) {
            for _ in 0..slot.per_cycle as usize {
                inputs.push(sim.world().new_item(slot.kind));
            }
        }
        sim.world().with_machine(id, |w, m| {
            m.input = inputs;
            for _ in 0..work.cycle_ticks as usize + 2 {
                advance_cycle(w, m, 2.0, produce);
            }
            made.append(&mut m.output);
            made.extend(m.passed.take().unwrap_or_default());
        });
    }
    made.iter().map(|i| i.kind).collect()
}

#[test]
fn batches_make_as_many_as_they_say() {
    use ItemKind as K;
    use MachineType as M;
    let count = |ty, recipe| cycles(ty, recipe, 1);
    assert_eq!(count(M::ProductOwner, "twoPager"), [K::Story; 2]);
    assert_eq!(count(M::ProductStudio, "leanFeature"), [K::Feature]);
    assert_eq!(count(M::ProductStudio, "bigRelease"), [K::Feature; 4]);
    assert_eq!(count(M::ProductStudio, "monolith"), [K::App]);
    assert_eq!(count(M::ProductStudio, "trustUs"), [K::Platform]);
    assert_eq!(count(M::AiLab, "thinWrapper"), [K::AiFeature]);
    assert_eq!(count(M::AiLab, "distillation"), [K::AgentSuite]);
    assert_eq!(count(M::AiLab, "suiteOfSuites"), [K::AgentSuite; 3]);
}

/// A recipe of a client is another way, not a better one: it takes less of one thing and more of another, or makes more
/// in more time. None of them leaves anything to chance.
#[test]
fn what_clients_teach_makes_the_same_every_time_and_costs_something() {
    for (ty, id) in NAMED_CLIENTS.iter().flat_map(|c| c.recipes) {
        if building(ty).recipes.iter().find(|r| r.id == id).unwrap().work.answers.is_none() && ty != MachineType::EvalBench {
            let (one, ten) = (cycles(ty, id, 1), cycles(ty, id, 10));
            assert_eq!(ten, one.repeat(10), "{id}");
        }
        let all = building(ty).recipes;
        let r = all.iter().find(|r| r.id == id).unwrap();
        let same = |o: &&autonation_sim::config::RecipeDef| o.id != id && o.work.output == r.work.output && o.work.points.is_some() == r.work.points.is_some();
        for o in all.iter().filter(same) {
            let takes = |b: &autonation_sim::config::BuildingDef| b.input.iter().chain(b.more_inputs).map(|s| (s.kind, s.per_cycle)).collect::<Vec<_>>();
            assert!(takes(&r.work) != takes(&o.work) || r.work.cycle_ticks != o.work.cycle_ticks || r.work.batch != o.work.batch, "{id} is {}", o.id);
        }
    }
}

#[test]
fn support_answers_faster_or_with_more_ideas() {
    let of = |id: &str| building(MachineType::SupportDesk).recipes.iter().find(|r| r.id == id).unwrap().work.clone();
    let a = |id: &str| of(id).answers.unwrap();
    assert!(of("cannedAnswers").cycle_ticks < of("answers").cycle_ticks && a("cannedAnswers").renewals < a("answers").renewals);
    assert!(a("anythingElse").requests > a("answers").requests);
}

#[test]
fn shared_code_counts_as_writing_code_and_a_preprint_as_research() {
    let does = |set: &str, asked: &str| {
        let mut sim = sandbox();
        let id = put(&mut sim, MachineType::Office, set);
        autonation_sim::recipes::does(sim.state().machine(id).unwrap(), asked)
    };
    for id in ["writeCode", "sharedCode"] {
        assert!(does(id, "writeCode") && !does(id, "research"), "{id}");
    }
    assert!(!does("paperwork", "writeCode"));
    assert!(does("preprint", "research") && does("metaAnalysis", "research") && !does("research", "researchReview"));
}

/// What whoever stands in the street goes by: the client waits from their round on until they are served.
#[test]
fn a_client_waits_from_their_round_until_the_order_is_done() {
    let of = |id: &str| NAMED_CLIENTS.iter().find(|c| c.id == id).unwrap();
    let grind = of("daily-grind");
    let mut sim = campaign(0);
    assert!(!is_waiting(sim.state(), grind) && !has_order(sim.state(), grind), "they come a round later");
    sim = campaign(1);
    assert!(is_waiting(sim.state(), grind) && has_order(sim.state(), grind));
    assert!(take(&mut sim, grind.id).is_empty());
    assert!(is_waiting(sim.state(), grind) && !has_order(sim.state(), grind));
    sim.state_mut().orders[0].done = true;
    assert!(!is_waiting(sim.state(), grind));
    assert!(NAMED_CLIENTS.iter().all(|c| !is_waiting(sandbox().state(), c)), "a sandbox has no clients");
}

/// The investors hear a pitch exactly when it can be bought.
#[test]
fn a_pitch_is_ready_when_it_can_be_bought() {
    let mut sim = campaign(0);
    let next = MILESTONES[0];
    assert!(ready_to_pitch(sim.state()).is_none(), "nothing was shipped");
    let goal = next.requires_product.unwrap();
    deliver(&mut sim, goal.kind, goal.count as usize);
    sim.state_mut().company.cash = next.price - 1.0;
    assert!(ready_to_pitch(sim.state()).is_none(), "it costs more");
    sim.state_mut().company.cash = next.price;
    assert_eq!(ready_to_pitch(sim.state()).map(|m| m.index), Some(next.index));
    assert!(act(&mut sim, ActionKind::Pitch).is_empty());
    assert_eq!(sim.state().milestones_reached, [next.index]);
}
