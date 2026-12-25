use serde_json::json;
use sugarscape_dst::{Case, Random};
use sugarscape_engine::{Config, Simulation};
use sugarscape_experiments::Experiment;

/// Inputs that arrive from outside the program.
#[derive(Debug)]
pub struct Targets;

impl Targets {
    /// Values next to the limits and to the ends of the integer types.
    const BOUNDARIES: [u32; 14] = [
        0,
        1,
        2,
        3,
        Config::VISION_MAX,
        Config::VISION_MAX + 1,
        Config::CAPACITY_MAX,
        Config::CAPACITY_MAX + 1,
        Config::LIFESPAN_MAX,
        Config::LIFESPAN_MAX + 1,
        Config::CELLS_MAX,
        Config::CELLS_MAX + 1,
        u32::MAX - 1,
        u32::MAX,
    ];
    /// Larger valid worlds are refused by the fuzzer, not the engine, to keep cases fast.
    const CELLS_MAX: u64 = 1 << 12;
    /// Size of an agent in a snapshot.
    const AGENT_BYTES: usize = 24;
    const CORPUS: [&str; 4] = [
        include_str!("../../../experiments/inequality.toml"),
        include_str!("../../../experiments/geography.toml"),
        include_str!("../../../experiments/drought.toml"),
        include_str!("../../../experiments/scarcity.toml"),
    ];

    /// Attack each target once.
    pub fn run(case: &mut Case, random: &mut Random) {
        Self::snapshot(case, random);
        Self::experiment(case, random);
        Self::config(case, random);
    }

    fn config(case: &mut Case, random: &mut Random) {
        for _ in 0..random.within(1, 3) {
            let value = Self::BOUNDARIES[random.below(14) as usize];
            let config = &mut case.config;
            let ([sees_least, sees_most], [eats_least, eats_most]) =
                (&mut config.vision, &mut config.metabolism);
            let fields = [
                &mut config.width,
                &mut config.height,
                &mut config.agents,
                &mut config.capacity,
                &mut config.regrowth,
                &mut config.lifespan,
                &mut config.wealth,
                sees_least,
                sees_most,
                eats_least,
                eats_most,
            ];
            let choice = random.below(11) as usize;
            *fields.into_iter().nth(choice).expect("eleven fields") = value;
        }
        case.input = json!({ "target": "config" });
        let cells = u64::from(case.config.width) * u64::from(case.config.height);
        let valid = case.config.validate().is_ok();
        if valid && cells > Self::CELLS_MAX {
            return;
        }
        match Simulation::new(case.config.clone()) {
            Ok(mut simulation) => {
                assert!(valid);
                Self::live(&mut simulation, random);
            }
            Err(_) => assert!(!valid),
        }
    }

    fn snapshot(case: &mut Case, random: &mut Random) {
        let mut simulation = Simulation::new(case.config.clone()).expect("drawn within the limits");
        for _ in 0..random.below(8) {
            simulation.step(0).expect("no shock");
        }
        let original = simulation.snapshot();
        let mut bytes = original[..original.len() - blake3::OUT_LEN].to_vec();
        for _ in 0..random.within(1, 3) {
            let length = u32::try_from(bytes.len()).expect("small worlds");
            let at = random.below(length) as usize;
            // Half of the damage goes to the header, a small part of the bytes.
            let at = if random.below(2) == 0 { at % 80 } else { at };
            let word = at / 4 * 4;
            match random.below(8) {
                0 => bytes[at] ^= 1 << random.below(8),
                1 => bytes.truncate(at.max(1)),
                2 => bytes.extend_from_slice(&[0; Self::AGENT_BYTES]),
                // Repeat the previous agent's field, or erase a wealth.
                3 if word >= Self::AGENT_BYTES && word + 4 <= bytes.len() => {
                    bytes.copy_within(word - Self::AGENT_BYTES..word - Self::AGENT_BYTES + 4, word);
                }
                4 => bytes.iter_mut().skip(word).take(8).for_each(|byte| *byte = 0),
                _ => {
                    let value = Self::BOUNDARIES[random.below(14) as usize];
                    if let Some(target) = bytes.get_mut(word..word + 4) {
                        target.copy_from_slice(&value.to_le_bytes());
                    }
                }
            }
        }
        let sealed = random.below(8) > 0;
        let seal = blake3::hash(if sealed { &bytes } else { b"broken" });
        bytes.extend_from_slice(seal.as_bytes());
        case.input = json!({ "target": "snapshot", "bytes": bytes });
        if let Ok(mut restored) = Simulation::restore(&bytes) {
            assert!(sealed, "a broken seal passed");
            assert_eq!(restored.snapshot(), bytes, "accepted bytes are not canonical");
            let agents = restored.agents();
            assert!(agents.is_sorted_by(|a, b| a.id < b.id), "identities repeat");
            assert!(agents.iter().all(|agent| agent.wealth > 0), "the dead were restored");
            Self::live(&mut restored, random);
        }
    }

    fn experiment(case: &mut Case, random: &mut Random) {
        let mut text = Self::CORPUS[random.below(4) as usize].as_bytes().to_vec();
        for _ in 0..random.within(1, 4) {
            let length = u32::try_from(text.len()).expect("small files");
            let (a, b) = (random.below(length) as usize, random.below(length) as usize);
            let (start, end) = (a.min(b), a.max(b).min(a.min(b) + 40));
            match random.below(4) {
                0 => text[a] = b"0129-=[]{}.,\"\n#e_"[random.below(17) as usize],
                1 => drop(text.drain(start..end)),
                2 => {
                    let copied = text[start..end].to_vec();
                    text.splice(b..b, copied);
                }
                _ => {
                    let value = Self::BOUNDARIES[random.below(14) as usize].to_string();
                    let digits = (a..text.len()).find(|&i| text[i].is_ascii_digit()).unwrap_or(a);
                    text.splice(digits..=digits, value.into_bytes());
                }
            }
            if text.is_empty() {
                return;
            }
        }
        let text = String::from_utf8_lossy(&text);
        case.input = json!({ "target": "experiment", "text": text });
        if let Ok(experiment) = Experiment::parse(&text) {
            assert!(!experiment.arms.is_empty() && experiment.arms.len() <= Experiment::ARMS_MAX);
            for arm in &experiment.arms {
                assert!(arm.config.validate().is_ok(), "an accepted arm cannot run");
                assert!(!arm.name.contains(['/', '\\', '.']), "a name escapes its directory");
            }
        }
    }

    /// The engine audits itself on every step; surviving a few is the check.
    fn live(simulation: &mut Simulation, random: &mut Random) {
        for _ in 0..4 {
            let shock = random.within(0, simulation.config().capacity);
            if simulation.step(shock).is_err() {
                assert_eq!(simulation.tick(), u32::MAX, "only an exhausted clock refuses");
            }
        }
    }
}
