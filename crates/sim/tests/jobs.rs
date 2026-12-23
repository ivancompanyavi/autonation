//! The first shop job, Hire & Sons: its rules, and a scripted owner's test of the puzzle. It has to have more
//! than one way to be solved, and the short cuts must not work.

use autonation_sim::config::{JOB_RULES, JOBS, MILESTONES, TICKS_PER_MINUTE, building, job};
use autonation_sim::inspect::{active_tip, machine_io, machine_status, placement_view, run_view, unlock_hint};
use autonation_sim::jobs::{JobStage, JobView, cells_used, check_view, job_at, job_view, spent};
use autonation_sim::scenarios::{DOUBTED_TO_PHONES, DOUBTED_TO_PHONES_TIDY, PHONE_BESIDE_THE_BOT, RoomPlan, on_campus, room_actions, shop_job};
use autonation_sim::types::{LineType, Medal};
use autonation_sim::{Action, ActionKind, CreateOptions, EntityType, EventLevel, ItemKind, Layer, MachineType, Sim};

const SHOP: &str = "agency";
const SEEDS: [u32; 6] = [1, 2, 7, 42, 99, 12345];

/// The three ways that look like they should do for step 3, and don't.
const MATCH_EVERYBODY: RoomPlan = RoomPlan {
    floor: ["", "", ".>>>>>>>>D>.", ".........^..", ".........^..", ".........^..", ".........^..", ""],
    lines: ["", "....pppppp..", "", "", "", "", "", ""],
};
const SHRED_THE_DOUBTED: RoomPlan = RoomPlan {
    floor: ["", "", ".>B>>>>>>D>.", "..v......^..", "..X......^..", ".........^..", ".........^..", ""],
    lines: ["", ".cbppppppp..", "", "", "", "", "", ""],
};
const ONE_PHONE: RoomPlan = RoomPlan {
    floor: ["", "", ".>B>>>>>>D>.", "..vpv....^..", "..>^X....^..", ".........^..", ".........^..", ""],
    lines: ["", ".cbppppppp..", "..p.........", "..p.........", "", "", "", ""],
};
const THREE_PHONES: RoomPlan = RoomPlan {
    floor: ["", "", ".vv<>>>>>D>.", ".v^pvpvpv^..", ".v.^X^X^X^..", ".>>S>S>^.^..", ".........^..", ""],
    lines: ["", "..pppppppp..", "..p.p.p.....", "..p.p.p.....", "", "", "", ""],
};

fn apply(sim: &mut Sim, actions: Vec<Action>) {
    for a in actions {
        let said = a.clone();
        assert_eq!(act(sim, a), Vec::<String>::new(), "{said:?}");
    }
}

/// Queue and apply; the warnings that came back.
fn act(sim: &mut Sim, a: impl Into<Action>) -> Vec<String> {
    sim.queue(a);
    sim.apply_pending().into_iter().filter(|e| e.level == EventLevel::Warn).map(|e| e.text).collect()
}

fn view(sim: &mut Sim) -> JobView {
    job_view(sim.world(), SHOP).unwrap()
}

fn clear() -> Action {
    ActionKind::ClearRoom { job: SHOP.into() }.into()
}

/// The room with `plan` in it, held to step `step` of the brief from now on.
fn with_line(seed: u32, plan: &RoomPlan, model: &str, step: usize) -> Sim {
    let mut sim = shop_job(seed, SHOP);
    sim.state_mut().jobs[0].step = step;
    apply(&mut sim, room_actions(SHOP, plan, model));
    sim
}

fn troubles(sim: &mut Sim) -> String {
    let ids: Vec<u32> = sim.state().entities.values().filter_map(|e| e.as_machine().map(|m| m.id)).collect();
    let line = |id: u32, sim: &mut Sim| {
        let m = sim.state().machine(id).unwrap();
        let (ty, x, y) = (m.ty, m.x - 64, m.y - 44);
        machine_status(sim.world(), id).map(|s| format!("{ty:?} {x},{y}: {}", s.message)).unwrap_or_default()
    };
    ids.into_iter().map(|id| line(id, sim)).collect::<Vec<_>>().join("\n")
}

/// Minutes until step `step` is done, if it gets done.
fn minutes_to_pass(plan: &RoomPlan, model: &str, step: usize, seed: u32, most: u32) -> Option<u32> {
    let mut sim = with_line(seed, plan, model, step);
    let passed = (1..=most).find(|_| {
        sim.run(TICKS_PER_MINUTE);
        sim.state().jobs[0].step > step
    });
    let v = view(&mut sim);
    println!("  seed {seed}: {passed:?} min; {} (held {:.0}%)", v.does, v.held * 100.0);
    if std::env::var("SHOW").is_ok() {
        println!("{}", troubles(&mut sim));
    }
    passed
}

fn passes(name: &str, plan: &RoomPlan, model: &str, step: usize) {
    println!("{name}, step {}", step + 1);
    for seed in SEEDS {
        let took = minutes_to_pass(plan, model, step, seed, 12);
        assert!(took.is_some(), "{name} should do step {} (seed {seed})", step + 1);
    }
}

fn never_passes(name: &str, plan: &RoomPlan, model: &str, step: usize) {
    println!("{name}, step {}", step + 1);
    for seed in SEEDS {
        assert_eq!(minutes_to_pass(plan, model, step, seed, 40), None, "{name} should not do step {} (seed {seed})", step + 1);
    }
}

// ------------------------------------------------------------------ the puzzle

#[test]
fn step_one_takes_a_desk() {
    passes("a desk", &MATCH_EVERYBODY, "1.0", 0);
}

#[test]
fn step_two_takes_a_bot_on_another_model() {
    never_passes("a desk alone", &MATCH_EVERYBODY, "1.0", 1);
    never_passes("a bot on the model that writes them", &SHRED_THE_DOUBTED, "2.0", 1);
    passes("a bot on an older model", &SHRED_THE_DOUBTED, "1.0", 1);
}

/// The design's condition: at least two different lines. They check people in a different order.
#[test]
fn step_three_has_more_than_one_answer() {
    passes("the doubted to two phones", &DOUBTED_TO_PHONES, "1.0", 2);
    passes("a phone beside the bot", &PHONE_BESIDE_THE_BOT, "1.0", 2);
    passes("the tidy one", &DOUBTED_TO_PHONES_TIDY, "1.0", 2);
}

#[test]
fn step_three_has_no_short_cut() {
    never_passes("shredding the doubted", &SHRED_THE_DOUBTED, "1.0", 2);
    never_passes("one phone", &ONE_PHONE, "1.0", 2);
    never_passes("phones only", &THREE_PHONES, "1.0", 2);
    never_passes("two phones behind a bot that likes everybody", &DOUBTED_TO_PHONES, "2.0", 2);
}

/// From the offer to gold, the way a player goes: each step's line grows out of the one before.
#[test]
fn the_whole_job() {
    let mut sim = shop_job(5, SHOP);
    let until = |sim: &mut Sim, step: usize| {
        for _ in 0..12 * TICKS_PER_MINUTE {
            if sim.state().jobs[0].step == step {
                return;
            }
            sim.step();
        }
        panic!("step {step}: {:?}\n{}", view(sim).does, troubles(sim));
    };
    let cash = |sim: &Sim| sim.state().company.cash;
    let before = cash(&sim);
    assert_eq!(view(&mut sim).stage, JobStage::Underway);
    apply(&mut sim, room_actions(SHOP, &MATCH_EVERYBODY, "1.0"));
    until(&mut sim, 1);
    // three in twelve were made up, and now somebody looks
    assert!(view(&mut sim).does.ends_with("1 in 4 fabricated"), "{}", view(&mut sim).does);
    apply(&mut sim, vec![clear()]);
    apply(&mut sim, room_actions(SHOP, &SHRED_THE_DOUBTED, "1.0"));
    until(&mut sim, 2);
    assert_eq!(view(&mut sim).stage, JobStage::Underway);
    let early = act(&mut sim, ActionKind::HandOver { job: SHOP.into() });
    assert_eq!(early, ["Mr Hire signs when the line does all that was asked."]);
    apply(&mut sim, vec![clear()]);
    apply(&mut sim, room_actions(SHOP, &DOUBTED_TO_PHONES, "1.0"));
    until(&mut sim, 3);
    let v = view(&mut sim);
    assert_eq!((v.stage, v.medal), (JobStage::Ready, Some(Medal::Silver)));
    assert_eq!(cash(&sim), before, "the client pays, and nothing comes in before the signature");

    // signed: income, the perk, and one signature is enough
    let reviewer = |sim: &mut Sim| autonation_sim::upgrades::upgrade_speed(sim.state(), MachineType::Reviewer);
    assert_eq!(reviewer(&mut sim), 1.0);
    apply(&mut sim, vec![ActionKind::HandOver { job: SHOP.into() }.into()]);
    assert_eq!(act(&mut sim, ActionKind::HandOver { job: SHOP.into() }).len(), 1);
    assert_eq!(view(&mut sim).stage, JobStage::Done);
    assert_eq!(reviewer(&mut sim), 1.15);
    sim.run(TICKS_PER_MINUTE);
    let silver = job(SHOP).unwrap().income * JOB_RULES.silver_income;
    assert!((cash(&sim) - before - silver).abs() < 1.0);

    // back for gold; meanwhile the shop keeps paying, whatever state its room is in
    apply(&mut sim, vec![clear()]);
    assert_eq!(view(&mut sim).medal, Some(Medal::Silver));
    apply(&mut sim, room_actions(SHOP, &DOUBTED_TO_PHONES_TIDY, "1.0"));
    sim.run(8 * TICKS_PER_MINUTE);
    let v = view(&mut sim);
    assert_eq!((v.medal, v.next_medal), (Some(Medal::Gold), None), "{} cells for {}", v.cells, v.spent);
    // what is taken away again doesn't take the medal
    apply(&mut sim, vec![clear()]);
    sim.run(5 * TICKS_PER_MINUTE);
    assert_eq!(view(&mut sim).medal, Some(Medal::Gold));
}

/// A finished line that is stripped can't earn a better medal with what it delivered before.
#[test]
fn a_medal_is_for_one_line() {
    let mut sim = with_line(3, &DOUBTED_TO_PHONES, "1.0", 2);
    // more than silver allows
    let (x, y) = (job(SHOP).unwrap().room.x, job(SHOP).unwrap().room.y);
    apply(&mut sim, vec![Action::place(MachineType::MatchingDesk, x, y + 6, 1)]);
    sim.run(10 * TICKS_PER_MINUTE);
    assert_eq!(view(&mut sim).medal, Some(Medal::Bronze));
    // taking the desk back is another line, and it starts from nothing
    act(&mut sim, ActionKind::Undo);
    assert_eq!(view(&mut sim).held, 0.0);
    apply(&mut sim, vec![clear()]);
    sim.run(TICKS_PER_MINUTE);
    assert_eq!(view(&mut sim).medal, Some(Medal::Bronze));
}

#[test]
fn what_was_solved_stays_solved_when_a_newer_model_writes_the_applications() {
    let mut sim = with_line(3, &DOUBTED_TO_PHONES, "1.0", 2);
    let bot = sim.state().entities.values().find_map(|e| e.as_machine().filter(|m| m.ty == MachineType::ScreeningBot)).unwrap().id;
    assert!(!check_view(sim.world(), bot).unwrap().blind);
    sim.state_mut().unlocked_models.push("3.0".into());
    sim.run(12 * TICKS_PER_MINUTE);
    assert_eq!(view(&mut sim).stage, JobStage::Ready);
    assert!(check_view(sim.world(), bot).unwrap().how.contains("Model 3.0 writes"));
    // and 2.0 has stopped being the one that is taken in
    sim.state_mut().machine_mut(bot).unwrap().model = Some("2.0".into());
    assert!(!check_view(sim.world(), bot).unwrap().blind);
    sim.state_mut().machine_mut(bot).unwrap().model = Some("3.0".into());
    let v = check_view(sim.world(), bot).unwrap();
    assert!(v.blind && v.how.contains("excellent"), "{v:?}");
    assert!(v.last.unwrap().starts_with("Doubted: "));
}

/// Every hand has the same people in it: the meter is about the line, not about luck.
#[test]
fn one_application_in_four_is_fabricated() {
    let mut sim = with_line(8, &MATCH_EVERYBODY, "1.0", 0);
    sim.run(10 * TICKS_PER_MINUTE);
    let j = &sim.state().jobs[0];
    let bad = j.delivered.iter().filter(|d| d.bad).count();
    assert!((22..=25).contains(&j.delivered.len()), "{}", j.delivered.len());
    assert!((5..=7).contains(&bad), "{bad}");
}

// ------------------------------------------------------------------ the room

#[test]
fn a_shop_asks_when_its_round_closes_and_once() {
    let mut sim = Sim::create(1, CreateOptions { tutorial: false, campaign: true, campus: true });
    let take = || ActionKind::TakeJob { job: SHOP.into() };
    assert_eq!(view(&mut sim).stage, JobStage::Closed);
    assert_eq!(act(&mut sim, take()), ["Hire & Sons manages without us until the Series B round closes."]);
    assert!(sim.state().entities.is_empty());
    sim.state_mut().milestones_reached = vec![1, 2, 3];
    assert_eq!(view(&mut sim).stage, JobStage::Offered);
    let (x, y) = (job(SHOP).unwrap().room.x + 5, job(SHOP).unwrap().room.y + 5);
    assert_eq!(act(&mut sim, Action::place(EntityType::Belt, x, y, 1)).len(), 1, "the room is shut");
    assert!(act(&mut sim, take()).is_empty());
    assert_eq!(sim.state().entities.len(), job(SHOP).unwrap().fixtures.len());
    assert_eq!(act(&mut sim, take()), ["Hire & Sons is a client already."]);
    // an open map has no shops, and a sandbox can start right away
    assert_eq!(job_view(Sim::create(1, CreateOptions::default()).world(), SHOP).unwrap().stage, JobStage::Closed);
    assert_eq!(view(&mut on_campus(1, vec![])).stage, JobStage::Offered);
}

#[test]
fn desk_sized_things_stay_in_the_shop_and_big_ones_out_of_it() {
    let mut sim = shop_job(1, SHOP);
    sim.state_mut().company.cash = 1e9;
    let r = &job(SHOP).unwrap().room;
    let (x, y) = (r.x + 5, r.y + 5);
    assert_eq!(act(&mut sim, Action::place(MachineType::Trash, x, y, 1)), ["That is far too big for a back room"]);
    assert_eq!(act(&mut sim, Action::place(MachineType::Shredder, 3, 3, 1)), ["That belongs in the back room of a shop"]);
    assert!(act(&mut sim, Action::place(MachineType::Shredder, x, y, 1)).is_empty());
    assert!(!sim.can_move(x, y, x, y, 3 - x, 3 - y));
    assert!(sim.can_move(x, y, x, y, 1, 0));
    // belts are at home in both, but don't travel
    assert!(act(&mut sim, Action::place(EntityType::Belt, 3, 3, 1)).is_empty());
    assert!(!sim.can_move(3, 3, 3, 3, x - 2, y - 3));
    // before anybody hires us there is nothing small to build
    let mut fresh = on_campus(1, vec![]);
    assert!(!fresh.buildable_types().iter().any(|t| t.machine().is_some_and(|m| building(m).small)));
    assert!(unlock_hint(fresh.world(), MachineType::Shredder.into()).unwrap().contains("back room"));
    assert!(sim.buildable_types().contains(&MachineType::Shredder.into()));
    assert!(!sim.buildable_types().contains(&MachineType::InTray.into()));
}

#[test]
fn what_came_with_the_room_stays() {
    let mut sim = shop_job(1, SHOP);
    let def = job(SHOP).unwrap();
    for f in def.fixtures {
        let (x, y) = (def.room.x + f.x, def.room.y + f.y);
        let no = ["That came with the room. It stays where it is."];
        assert_eq!(act(&mut sim, ActionKind::Remove { x, y, layer: None }), no);
        assert_eq!(act(&mut sim, ActionKind::Rotate { x, y }), no);
        assert!(!sim.can_move(x, y, x, y, 0, 1));
        assert_eq!(sim.entity_at(x, y, Layer::Building).unwrap().dir(), f.dir);
    }
}

#[test]
fn the_client_pays_and_gets_it_all_back() {
    let mut sim = shop_job(1, SHOP);
    let def = job(SHOP).unwrap();
    let cash = sim.state().company.cash;
    let (x, y) = (def.room.x + 2, def.room.y + 4);
    let phone = |i: i32| Action::place(MachineType::ReferencePhone, x + i, y, 1);
    let price = building(MachineType::ReferencePhone).price;
    let fit = (def.budget / price) as i32;
    apply(&mut sim, (0..fit).map(phone).collect());
    assert_eq!(view(&mut sim).spent, fit as f64 * price);
    let refused = act(&mut sim, phone(fit));
    assert!(refused[0].starts_with("Over the client's budget"), "{refused:?}");
    assert_eq!(placement_view(sim.world(), MachineType::ReferencePhone.into(), x + fit, y, 0).problems.len(), 1);
    assert!(run_view(sim.world(), EntityType::Belt, 90, 0, (x, y)).problems[0].starts_with("Over the client's"));
    // undo, remove and clear give it back, and the company's cash never moves
    act(&mut sim, ActionKind::Undo);
    assert_eq!(spent(sim.state(), def), (fit - 1) as f64 * price);
    act(&mut sim, ActionKind::Remove { x, y, layer: None });
    assert_eq!(spent(sim.state(), def), (fit - 2) as f64 * price);
    act(&mut sim, clear());
    assert_eq!((spent(sim.state(), def), cells_used(sim.state(), def)), (0.0, 0));
    act(&mut sim, ActionKind::Undo);
    assert_eq!(spent(sim.state(), def), (fit - 2) as f64 * price);
    assert_eq!(sim.state().company.cash, cash);
    // the best belts of the campus are no use here
    sim.state_mut().upgrades.push("fast-belts".into());
    act(&mut sim, ActionKind::Place { ty: EntityType::Belt, x, y: y + 1, dir: Some(1), model: None, tier: Some(1) });
    let laid = sim.entity_at(x, y + 1, Layer::Building).and_then(|e| e.as_belt().map(|b| (b.tier, b.paid)));
    assert!(laid.is_none_or(|b| b == (0, Some(JOB_RULES.connection_price))), "{laid:?}");
}

/// A shop at full tilt changes nothing the campus is judged by.
#[test]
fn a_shop_keeps_to_itself() {
    let mut sim = with_line(4, &DOUBTED_TO_PHONES, "1.0", 2);
    sim.state_mut().milestones_reached = vec![1, 2, 3, 4, 5];
    sim.step(); // what the two rounds raise
    let company = sim.state().company.clone();
    sim.run(6 * TICKS_PER_MINUTE);
    let st = sim.state();
    assert_eq!((st.stats.shipped, st.stats.trashed, st.stats.rejected), (0, 0, 0));
    assert_eq!((st.company.cash, st.company.energy), (company.cash, company.energy));
    assert!(st.company.leaderboard.as_ref().is_none_or(|l| l.trial.is_none() && l.bests.is_empty()));
    assert!(!st.tutorial.narrated.iter().any(|n| n.contains("agent")), "{:?}", st.tutorial.narrated);
    let r = &job(SHOP).unwrap().room;
    assert!(sim.compute_network_at(r.x + 1, r.y + 1).is_none(), "no training on the client's router");
    assert!(active_tip(sim.world()).is_none());
}

#[test]
fn a_job_in_progress_survives_a_save() {
    let mut a = with_line(9, &PHONE_BESIDE_THE_BOT, "1.0", 2);
    a.run(1000);
    let mut b = Sim::deserialize_on_campus(&a.serialize()).unwrap().0;
    a.run(3000);
    b.run(3000);
    assert_eq!(a.serialize(), b.serialize());
}

#[test]
fn the_tables_agree() {
    for def in JOBS {
        assert!(MILESTONES.iter().any(|m| m.index == def.requires_milestone));
        assert!(def.steps.windows(2).all(|s| s[1].bad <= s[0].bad && s[1].rate >= s[0].rate), "a brief only gets harder");
        let mut taken = std::collections::HashSet::new();
        for f in def.fixtures {
            assert!(building(f.ty).fixture && taken.insert((f.x, f.y)));
            assert_eq!(job_at(def.room.x + f.x, def.room.row() + f.y).map(|j| j.id), Some(def.id));
        }
        for &m in def.machines {
            assert!(building(m).small && !building(m).fixture && building(m).price > 0.0 && building(m).size == 1);
        }
    }
}

/// The words a player reads about the machines say what they do to people.
#[test]
fn the_machines_explain_themselves() {
    let mut sim = with_line(6, &DOUBTED_TO_PHONES, "1.0", 2);
    sim.run(4 * TICKS_PER_MINUTE);
    let find = |sim: &Sim, ty| sim.state().entities.values().find_map(|e| e.as_machine().filter(|m| m.ty == ty)).unwrap().id;
    let bot = find(&sim, MachineType::ScreeningBot);
    let phone = find(&sim, MachineType::ReferencePhone);
    let io = |sim: &mut Sim, id| machine_io(sim.world(), id).unwrap().makes.iter().map(|l| l.text.clone()).collect::<Vec<_>>().join("; ");
    assert!(io(&mut sim, bot).contains("People it doubts, fabricated or not"));
    assert!(io(&mut sim, phone).contains("Fabricated applications"));
    let last = check_view(sim.world(), phone).unwrap().last.unwrap();
    assert!(last.starts_with("A real person: ") || last.starts_with("Fabricated: "), "{last}");
    assert_eq!(view(&mut sim).asks, "8 placements a minute, at most 1 in 20 fabricated");
    assert_eq!(sim.state().stats.produced_of(ItemKind::Placement) > 0, true);
    assert!(sim.networks(LineType::PowerLine)[0].ratio >= 1.0, "four sockets are enough for it");
}
