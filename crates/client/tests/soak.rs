//! A restless player (`soak`) in every scenario, headless: nothing may panic, and what is drawn must be
//! somewhere. The desktop game does the same for longer, with the engine (`crates/game3d/tools/soak.sh`).
//! `SOAK_SECONDS=600 cargo test -p autonation-client --test soak` plays longer, `SOAK_SEED=7` differently.

use autonation_client::hud::hud;
use autonation_client::motion::Motion;
use autonation_client::soak::{SCENARIOS, Soak};
use autonation_client::{Game, Start, Storage, scene, sound};

#[derive(Default)]
struct Memory(Option<String>);

impl Storage for Memory {
    fn read(&self) -> Option<String> {
        self.0.clone()
    }
    fn write(&mut self, json: &str) -> bool {
        self.0 = Some(json.to_string());
        true
    }
}

fn env(name: &str, usual: u64) -> u64 {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(usual)
}

fn play(scenario: &str) {
    let (seconds, seed) = (env("SOAK_SECONDS", 120), env("SOAK_SEED", 1));
    let mut g = Game::new(Start::from_name(scenario, seed as u32).expect("a scenario"));
    let (mut player, mut store, mut motion) = (Soak::new(seed), Memory::default(), Motion::default());
    const DT: f32 = 0.1;
    for frame in 0..seconds * 10 {
        // what the adapter asks for in every frame
        let shown = hud(&mut g, false);
        let input = player.play(&mut g, &shown, DT);
        g.frame(&input, &mut store);
        let sound = sound::mix(&mut g);
        let alpha = g.alpha();
        motion.update(&mut g.sim, alpha);
        scene::moods(&mut g.sim);
        scene::hologram(&mut g);
        scene::highlight(&g);
        let when = || format!("{scenario}, seed {seed}, {} s, after {} deeds", frame / 10, player.deeds);
        assert!(g.camera().0.is_finite() && g.camera().1.is_finite(), "the player is nowhere: {}", when());
        assert!(scene::drawn(&g.sim).iter().all(|d| d.pos.is_finite()), "a building is nowhere: {}", when());
        assert!(scene::items(&g.sim, alpha).iter().all(|i| i.pos.is_finite() && i.yaw.is_finite()), "an item is nowhere: {}", when());
        assert!(sound.ears.is_finite() && sound.loops.iter().all(|l| l.gain.is_finite() && l.speed > 0.0), "a sound is broken: {}", when());
        assert!(g.sim.state().company.cash.is_finite(), "the money is gone: {}", when());
    }
    let s = g.sim.state();
    println!("{scenario}: {} deeds, {} s of game, {} pieces stand, {} items move", player.deeds, s.tick / 20, s.entities.len(), scene::items(&g.sim, 0.0).len());
    assert!(player.deeds as u64 > seconds / 3, "{scenario}: it hardly did anything");
}

macro_rules! scenarios {
    ($($name:ident: $scenario:literal,)*) => {
        $(#[test] fn $name() { play($scenario) })*
        #[test]
        fn all_of_them_are_played() {
            assert_eq!(SCENARIOS.to_vec(), [$($scenario),*]);
        }
    };
}

scenarios! {
    tutorial: "tutorial",
    sandbox: "sandbox",
    sample: "sample",
    garage: "garage",
    seed: "seed",
    products: "products",
    company: "company",
    halls: "halls",
    after_ipo: "after-ipo",
    junctions: "junctions",
}
