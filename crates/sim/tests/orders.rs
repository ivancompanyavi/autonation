//! The clients with a name: their orders, what spoils one, and the recipes that they teach.

use autonation_sim::clients::{ClientView, OrderStage, clients_view, has_learned};
use autonation_sim::config::{BUGS, BUILDINGS, Level, MILESTONES, NAMED_CLIENTS, OrderGoal, TICKS_PER_MINUTE, building};
use autonation_sim::inspect::{recipes_of_type, recipes_view};
use autonation_sim::recipes::recipe_of;
use autonation_sim::sprints::{finish_sprints, work_key};
use autonation_sim::stages::belts::ship;
use autonation_sim::stages::machines::{advance_cycle, produce};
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
        ship(sim.world(), kind, false);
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
    assert!(act(sim, ActionKind::SetRecipe { x: 10, y: 10, recipe: recipe.into() }).is_empty(), "{recipe}");
    if building(ty).posts.is_some_and(|p| !p.optional) {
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
fn an_order_is_counted_from_the_day_it_is_taken_and_pays_from_the_day_it_is_done() {
    let mut sim = campaign(0);
    deliver(&mut sim, ItemKind::Feature, 5);
    assert_eq!(view(&mut sim, "hire-and-sons").stage, OrderStage::Offered);
    assert!(take(&mut sim, "hire-and-sons").is_empty());
    deliver(&mut sim, ItemKind::Feature, 9);
    let v = view(&mut sim, "hire-and-sons");
    assert_eq!((v.stage, v.count, v.target), (OrderStage::Underway, 9, 10));
    // taking it again changes nothing
    take(&mut sim, "hire-and-sons");
    assert_eq!(view(&mut sim, "hire-and-sons").count, 9);
    assert!(!learn(&mut sim, "hire-and-sons", "crunch").is_empty());
    deliver(&mut sim, ItemKind::Feature, 1);
    let v = view(&mut sim, "hire-and-sons");
    assert_eq!((v.stage, v.count), (OrderStage::Teaching, 10));

    let cash = sim.state().company.cash;
    sim.run(TICKS_PER_MINUTE as u32);
    assert!((sim.state().company.cash - cash - v.pays).abs() < 0.01);
    let mut loaded = Sim::deserialize(&sim.serialize()).unwrap();
    assert_eq!(clients_view(loaded.world()), clients_view(sim.world()));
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
    assert!(has_learned(sim.state(), MachineType::Office, "crunch"), "a sandbox knows them all");
}

/// Takes the order, delivers, does what spoils it, and says how far it is before and after.
fn spoil(rounds: u32, client: &str, kind: ItemKind, spoil: impl FnOnce(&mut Sim)) -> (u64, u64) {
    let mut sim = campaign(rounds);
    take(&mut sim, client);
    deliver(&mut sim, kind, 5);
    let before = view(&mut sim, client).count;
    spoil(&mut sim);
    let cash = sim.state().company.cash;
    sim.run(20);
    assert!(sim.state().company.cash >= cash, "a spoiled order costs nothing");
    (before, view(&mut sim, client).count)
}

#[test]
fn what_a_client_does_not_want_starts_the_count_again() {
    use ItemKind::*;
    assert_eq!(spoil(1, "sweat-equity", Feature, |s| ship(s.world(), Feature, true)), (5, 0));
    assert_eq!(spoil(2, "grandmas-crumbs", App, |s| s.state_mut().stats.sent_back += 1), (5, 0));
    assert_eq!(spoil(3, "suds-and-duds", Platform, |s| s.state_mut().tickets = 150.0), (5, 0));
    assert_eq!(spoil(1, "daily-grind", AiFeature, |s| ship(s.world(), Feature, true)), (5, 5), "it asked for nothing of the kind");
    // an office full of bugs
    let full = |s: &mut Sim| {
        let id = put(s, MachineType::Office, "writeCode");
        let bugs = (0..BUGS.storage as u32).map(|i| Item::new(9000 + i, Bug)).collect();
        let m = s.state_mut().machine_mut(id).unwrap();
        m.bugs = Some(bugs);
        m.input = (0..4).map(|i| Item::new(9100 + i, DesignedStory)).collect();
        s.run(400);
    };
    assert_eq!(spoil(0, "hire-and-sons", Feature, full), (5, 0));
    // a building with no power at all
    let dark = |s: &mut Sim| {
        put(s, MachineType::ProductStudio, "app");
    };
    assert_eq!(spoil(3, "paws-for-thought", Platform, dark), (5, 0));
    // a compute network with nothing behind it
    let queue = |s: &mut Sim| {
        put(s, MachineType::AiLab, "aiFeature");
    };
    assert_eq!(spoil(4, "accelerator", AgentSuite, queue), (5, 0));
    // docs on the belts
    let paper = |s: &mut Sim| {
        for x in 0..41 {
            act(s, Action::place(autonation_sim::EntityType::Belt, x, 20, 1).kind);
            let id = s.entity_at(x, 20, Layer::Building).unwrap().id();
            s.state_mut().belt_mut(id).unwrap().item = Some(Item::new(9000 + x as u32, Docs));
        }
    };
    assert_eq!(spoil(4, "dog-eared-books", AgentSuite, paper), (5, 0));
}

#[test]
fn a_review_counts_and_code_in_the_trash_starts_it_again() {
    let mut sim = campaign(2);
    take(&mut sim, "first-savings");
    sim.state_mut().stats.work.insert(work_key(MachineType::SeniorDesk, ItemKind::Code.key()), 60);
    sim.run(20);
    assert_eq!(view(&mut sim, "first-savings").count, 60);
    // the count is of code thrown away, and only of code
    act(&mut sim, Action::place(MachineType::Trash, 10, 10, 1).kind);
    act(&mut sim, Action::place(autonation_sim::EntityType::Belt, 9, 10, 1).kind);
    let throw = |sim: &mut Sim, kind| {
        let item = sim.world().new_item(kind);
        let belt = sim.entity_at(9, 10, Layer::Building).unwrap().id();
        sim.state_mut().belt_mut(belt).unwrap().item = Some(item);
        sim.run(100);
    };
    throw(&mut sim, ItemKind::Bug);
    assert_eq!(view(&mut sim, "first-savings").count, 60);
    throw(&mut sim, ItemKind::Code);
    assert_eq!((sim.state().stats.trashed, view(&mut sim, "first-savings").count), (2, 0));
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
    assert!(!ids(&mut sim).contains(&"crunch"));
    let refused = act(&mut sim, ActionKind::SetRecipe { x: 10, y: 10, recipe: "crunch".into() });
    assert!(refused[0].contains("client"), "{refused:?}");

    serve(&mut sim, "hire-and-sons");
    assert!(!learn(&mut sim, "hire-and-sons", "twoPager").is_empty(), "that is not theirs");
    assert!(learn(&mut sim, "hire-and-sons", "pairOfEyes").is_empty());
    assert!(!learn(&mut sim, "hire-and-sons", "crunch").is_empty(), "one each");
    assert!(ids(&mut sim).contains(&"pairOfEyes") && !ids(&mut sim).contains(&"crunch"));
    assert!(act(&mut sim, ActionKind::SetRecipe { x: 10, y: 10, recipe: "pairOfEyes".into() }).is_empty());
    assert_eq!(recipe_of(sim.state().machine(id).unwrap()).unwrap().id, "pairOfEyes");
    let v = view(&mut sim, "hire-and-sons");
    assert_eq!((v.stage, v.learned), (OrderStage::Served, Some("Pair of eyes")));

    serve(&mut sim, "daily-grind");
    let offer: Vec<_> = view(&mut sim, "daily-grind").lessons.iter().map(|l| l.id).collect();
    assert_eq!(offer, ["twoPager", "designSystem", "crunch"]);
    assert!(learn(&mut sim, "daily-grind", "crunch").is_empty());
    // a building with nothing to choose yet doesn't ask
    assert!(recipes_of_type(sim.world(), MachineType::DesignStudio).is_empty());
    serve(&mut sim, "sweat-equity");
    let offer: Vec<_> = view(&mut sim, "sweat-equity").lessons.iter().map(|l| l.id).collect();
    assert_eq!(offer, ["leanFeature", "bigRelease", "twoPager"], "the oldest that nobody taught");
}

// ---------------------------------------------------------------- what the recipes do

/// What `n` cycles make of the inputs of a cycle: (made, sent back, bugs). Everything has power and compute.
fn cycles(ty: MachineType, recipe: &str, n: usize, with: impl Fn(&mut Item)) -> (Vec<Item>, Vec<Item>, usize) {
    let mut sim = sandbox();
    let id = put(&mut sim, ty, recipe);
    let work = autonation_sim::entities::work(sim.state().machine(id).unwrap());
    assert_eq!(recipe_of(sim.state().machine(id).unwrap()).unwrap().id, recipe);
    let (mut made, mut back, mut bugs) = (vec![], vec![], 0);
    for _ in 0..n {
        let mut inputs = vec![];
        for slot in work.input.iter().chain(work.more_inputs) {
            for _ in 0..slot.per_cycle as usize {
                let mut item = sim.world().new_item(slot.kind);
                with(&mut item);
                inputs.push(item);
            }
        }
        sim.world().with_machine(id, |w, m| {
            m.input = inputs;
            let cycle = work.cycle_ticks as usize + 2;
            for _ in 0..cycle {
                advance_cycle(w, m, 2.0, produce);
            }
            made.append(&mut m.output);
            made.extend(m.passed.take().unwrap_or_default());
            back.append(&mut m.rejects);
            bugs += m.bugs.take().map_or(0, |b| b.len());
        });
    }
    (made, back, bugs)
}

fn right(_: &mut Item) {}

#[test]
fn offices_write_faster_cleaner_or_more() {
    let (usual, _, bugs) = cycles(MachineType::Office, "writeCode", 400, right);
    let (crunch, _, more) = cycles(MachineType::Office, "crunch", 400, right);
    let (pair, _, less) = cycles(MachineType::Office, "pairOfEyes", 400, right);
    let (copied, _, _) = cycles(MachineType::Office, "copyPaste", 400, right);
    assert_eq!((usual.len(), crunch.len(), pair.len(), copied.len()), (800, 800, 800, 1200));
    assert!(less * 2 < bugs && bugs * 3 < more * 2, "{less} {bugs} {more}");
    let ticks = |id| building(MachineType::Office).recipes.iter().find(|r| r.id == id).unwrap().work.cycle_ticks;
    assert!(ticks("crunch") < ticks("writeCode") && ticks("writeCode") < ticks("pairOfEyes"));
}

#[test]
fn batches_make_as_many_as_they_say() {
    use MachineType as M;
    let count = |ty, recipe| cycles(ty, recipe, 1, right).0.iter().map(|i| i.kind).collect::<Vec<_>>();
    assert_eq!(count(M::ProductOwner, "twoPager"), [ItemKind::Story; 2]);
    assert_eq!(count(M::ProductStudio, "leanFeature"), [ItemKind::Feature]);
    assert_eq!(count(M::ProductStudio, "bigRelease"), [ItemKind::Feature; 4]);
    assert_eq!(count(M::ProductStudio, "monolith"), [ItemKind::App]);
    assert_eq!(count(M::ProductStudio, "trustUs"), [ItemKind::Platform]);
    assert_eq!(count(M::DemoRoom, "demoDay"), [ItemKind::AcceptedFeature; 5]);
    assert_eq!(count(M::AiLab, "thinWrapper"), [ItemKind::AiFeature]);
    assert_eq!(count(M::AiLab, "distillation"), [ItemKind::AgentSuite]);
    assert_eq!(count(M::AiLab, "suiteOfSuites"), [ItemKind::AgentSuite; 3]);
    assert_eq!(count(M::AlignmentOffice, "executiveSummary"), [ItemKind::Data; 3]);
}

#[test]
fn a_big_pull_request_and_a_demo_day_still_look_at_each_one() {
    let every_other = |i: &mut Item| {
        i.defective = i.id % 2 == 0;
        i.misread = i.id % 2 == 0;
    };
    let (good, bad, _) = cycles(MachineType::SeniorDesk, "bigPullRequest", 1, every_other);
    assert_eq!((good.len(), bad.len()), (3, 3));
    assert!(good.iter().all(|b| b.validated && !b.defective) && bad.iter().all(|b| b.defective));
    let (taken, back, _) = cycles(MachineType::DemoRoom, "demoDay", 2, every_other);
    assert!(taken.len() + back.len() == 10 && taken.len().abs_diff(back.len()) <= 2);
    assert!(back.iter().all(|i| i.kind == ItemKind::CorrectedStory));
}

#[test]
fn a_design_system_now_and_then_draws_the_wrong_screen() {
    let wrong = |recipe| cycles(MachineType::DesignStudio, recipe, 500, right).0.iter().filter(|s| s.misread).count();
    assert_eq!(wrong("design"), 0);
    assert!((25..=80).contains(&wrong("designSystem")), "{}", wrong("designSystem"));
}

#[test]
fn a_shorter_report_and_less_review_of_papers() {
    let reports = |recipe| cycles(MachineType::EvalBench, recipe, 60, right).0.iter().filter(|i| i.kind == ItemKind::EvalReport).count();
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

#[test]
fn support_answers_faster_or_better() {
    let answers = |id: &str| building(MachineType::SupportDesk).recipes.iter().find(|r| r.id == id).unwrap().work.answers.unwrap();
    let (usual, canned, escalated) = (answers(building(MachineType::SupportDesk).recipes[0].id), answers("cannedAnswers"), answers("escalation"));
    assert!(canned.renewals < usual.renewals && canned.bugs >= usual.bugs, "canned answers cost something");
    assert!(escalated.bugs == 0 && usual.bugs > 0 && escalated.requests == usual.requests);
}

#[test]
fn a_crunch_counts_as_writing_code_and_a_preprint_as_research() {
    let does = |set: &str, asked: &str| {
        let mut sim = sandbox();
        let id = put(&mut sim, MachineType::Office, set);
        autonation_sim::recipes::does(sim.state().machine(id).unwrap(), asked)
    };
    for id in ["writeCode", "crunch", "pairOfEyes", "copyPaste"] {
        assert!(does(id, "writeCode") && !does(id, "research") && !does(id, "fix"), "{id}");
    }
    assert!(does("preprint", "research") && does("metaAnalysis", "research") && !does("research", "researchReview"));
}
