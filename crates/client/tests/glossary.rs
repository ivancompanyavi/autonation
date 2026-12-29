//! The Glossary window: what is listed, the page of a thing and of a building, and the way between them.

use autonation_client::glossary::{Entry, Glossary, Group, Subject};
use autonation_client::hud::hud;
use autonation_client::saves::Memory;
use autonation_client::{Command, Game, Input, Panel, Start};
use autonation_sim::config::Thing;
use autonation_sim::{EntityType, ItemKind, MachineType};

const FEATURE: Subject = Subject::Thing(Thing::Item(ItemKind::Feature));

fn press(g: &mut Game, c: Command) -> Option<Glossary> {
    g.frame(&Input { dt: 0.05, pointer_locked: true, commands: vec![c], ..Input::default() }, &mut Memory::default());
    hud(g, false).glossary
}

fn read(g: &mut Game, s: Subject) -> Glossary {
    press(g, Command::Read(s)).expect("it is open")
}

fn company() -> Game {
    let mut g = Game::new(Start::Tutorial(1));
    press(&mut g, Command::SkipTutorial);
    g
}

fn group<'a>(b: &'a Glossary, title: &str) -> &'a Group {
    b.page.groups.iter().find(|s| s.title == title).unwrap_or_else(|| panic!("no {title} in {:?}", b.page))
}

fn building(ty: MachineType) -> Subject {
    Subject::Type(EntityType::Machine(ty))
}

fn names(b: &Glossary) -> Vec<&str> {
    b.list.iter().flat_map(|s| &s.entries).map(|e| e.name.as_str()).collect()
}

fn to(entries: &[Entry], s: Subject) -> &Entry {
    entries.iter().find(|e| e.to == Some(s)).unwrap_or_else(|| panic!("no way to {s:?} from {entries:?}"))
}

#[test]
fn it_opens_and_closes_and_remembers_the_page() {
    let mut g = company();
    let b = press(&mut g, Command::ToggleGlossary).expect("open");
    assert_eq!(g.panel, Some(Panel::Glossary));
    assert_eq!(b.list.iter().flat_map(|s| &s.entries).filter(|e| e.chosen).count(), 1);
    assert!(!b.page.text.is_empty());
    read(&mut g, FEATURE);
    assert!(press(&mut g, Command::ToggleGlossary).is_none());
    assert_eq!(press(&mut g, Command::ToggleGlossary).unwrap().page.title, "Features");
}

#[test]
fn a_thing_says_where_it_is_made_and_who_needs_it_and_leads_there() {
    let mut g = company();
    let b = read(&mut g, FEATURE);
    let made = to(&group(&b, "Made in").entries, building(MachineType::ProductStudio)).clone();
    assert!(made.note.contains("/min, out of code blocks"), "{made:?}");
    let sold = to(&group(&b, "Needed by").entries, building(MachineType::ShipIt));
    assert_eq!(sold.note, "Sells them for cash");
    // what is not open yet is only counted, at the end
    let (last, open) = group(&b, "Needed by").entries.split_last().unwrap();
    assert!(last.to.is_none() && last.name.ends_with(" more later") && open.iter().all(|e| e.to.is_some()), "{b:?}");

    // nobody the player can have needs it yet
    let mut start = Game::new(Start::Tutorial(1));
    let code = read(&mut start, Subject::Thing(Thing::Item(ItemKind::Code)));
    let needed = &group(&code, "Needed by").entries;
    assert!(needed.len() == 1 && needed[0].name.ends_with(" later") && !needed[0].name.contains("more"), "{needed:?}");

    let code = read(&mut g, Subject::Thing(Thing::Item(ItemKind::Code)));
    let office = to(&group(&code, "Made in").entries, building(MachineType::Office));
    assert!(office.note.ends_with("out of designed stories or planned stories"), "{office:?}");

    let studio = read(&mut g, made.to.unwrap());
    assert_eq!(studio.page.title, autonation_sim::config::building(MachineType::ProductStudio).name);
    let takes = studio.page.groups.iter().find(|s| s.title.starts_with("Takes")).unwrap();
    let code = to(&takes.entries, Subject::Thing(Thing::Item(ItemKind::Code)));
    let recipes = group(&studio, "Its recipes: choose one in its panel");
    assert_eq!(recipes.entries.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["Feature", "3 more later"]);
    assert_eq!(read(&mut g, code.to.unwrap()).page.title, "Code blocks");
}

#[test]
fn a_building_can_be_picked_up_from_its_page() {
    let mut g = company();
    let b = read(&mut g, building(MachineType::Reception));
    assert!(!b.page.text.is_empty() && b.page.facts.iter().any(|f| f.0 == "Cost"));
    to(&group(&b, "Makes").entries, Subject::Thing(Thing::Item(ItemKind::Request)));
    assert!(press(&mut g, b.page.build.unwrap().command).is_none());
    assert_eq!(g.hand, Some(EntityType::Machine(MachineType::Reception)));
    // and with a building in hand it opens on that one
    let desk = EntityType::Machine(MachineType::Office);
    press(&mut g, Command::Hold(desk));
    assert_eq!(press(&mut g, Command::ToggleGlossary).unwrap().page.title, "Office");
}

#[test]
fn the_panel_of_a_machine_leads_to_its_page() {
    let mut g = Game::new(Start::from_name("sample", 1).unwrap());
    let m = g.sim.state().entities.values().find_map(|e| e.as_machine()).unwrap().clone();
    g.panel = Some(Panel::Machine(m.id));
    let about = hud(&mut g, false).machine.unwrap().buttons.into_iter().find(|b| b.label == "About it").expect("a way there");
    let b = press(&mut g, about.command).expect("it is open");
    assert_eq!(b.page.icon, autonation_client::icons::Icon::Type(m.ty.into()));
    assert!(b.page.build.is_some());
}

#[test]
fn it_lists_only_what_is_unlocked() {
    let mut g = company();
    let early = press(&mut g, Command::ToggleGlossary).unwrap();
    assert!(names(&early).contains(&"Reception") && !names(&early).contains(&"Boardroom") && !names(&early).contains(&"Apps"));
    let mut g = Game::new(Start::Sandbox(1));
    let all = press(&mut g, Command::ToggleGlossary).unwrap();
    assert!(names(&all).contains(&"Boardroom") && names(&all).contains(&"Apps") && names(&all).len() > names(&early).len());
    // every page there is can be read
    for s in all.list.iter().flat_map(|s| &s.entries).filter_map(|e| e.to).collect::<Vec<_>>() {
        let b = read(&mut g, s);
        assert!(!b.page.title.is_empty() && !b.page.text.is_empty(), "{s:?}");
        for e in b.page.groups.iter().flat_map(|s| &s.entries) {
            assert!(!e.name.is_empty() && !e.note.contains("undefined"), "{s:?}: {e:?}");
        }
    }
}
