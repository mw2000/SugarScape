use serde_json::json;
use sugarscape_dst::{Case, Random};
use sugarscape_engine::{Action, Config, Government, Origin, Simulation};
use sugarscape_experiments::Experiment;

/// Inputs that arrive from outside the program.
#[derive(Debug)]
pub struct Targets;

impl Targets {
    /// Values next to the limits and to the ends of the integer types.
    const BOUNDARIES: [u32; 20] = [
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
        Config::TRADE_MAX + 1,
        Config::CASH_MAX,
        Config::CASH_MAX + 1,
        Config::ROUNDS_MAX + 1,
        Government::WHOLE,
        Government::WHOLE + 1,
        Config::CELLS_MAX,
        Config::CELLS_MAX + 1,
        u32::MAX - 1,
        u32::MAX,
    ];
    /// Larger valid worlds are refused by the fuzzer, not the engine, to keep cases fast.
    const CELLS_MAX: u64 = 1 << 12;
    /// Size of an agent in a snapshot.
    const AGENT_BYTES: usize = 76;
    /// Size of everything before the land.
    const HEADER_BYTES: usize = 228;
    const CORPUS: [&str; 8] = [
        include_str!("../../../experiments/inequality.toml"),
        include_str!("../../../experiments/geography.toml"),
        include_str!("../../../experiments/drought.toml"),
        include_str!("../../../experiments/scarcity.toml"),
        include_str!("../../../experiments/trade.toml"),
        include_str!("../../../experiments/inheritance.toml"),
        include_str!("../../../experiments/ubi.toml"),
        include_str!("../../../experiments/funding.toml"),
    ];

    /// Attack each target once.
    pub fn run(case: &mut Case, random: &mut Random) {
        Self::snapshot(case, random);
        Self::experiment(case, random);
        Self::config(case, random);
    }

    fn config(case: &mut Case, random: &mut Random) {
        for _ in 0..random.within(1, 3) {
            let value = Self::BOUNDARIES[random.below(20) as usize];
            let config = &mut case.config;
            let [spice, fertility] = [&mut config.spice, &mut config.fertility]
                .map(|range| range.get_or_insert([1, 4]).each_mut());
            let [spice_least, spice_most] = spice;
            let [fertile_from, fertile_until] = fertility;
            let [sees_least, sees_most] = &mut config.vision;
            let [eats_least, eats_most] = &mut config.metabolism;
            let [dies_first, dies_last] = &mut config.lifespan;
            let market = config.market.get_or_insert_default();
            let government = config.government.get_or_insert_default();
            let mut brackets = [1_000, 50, 5_000];
            let [low_rate, high_from, high_rate] = &mut brackets;
            let fields = [
                &mut config.width,
                &mut config.height,
                &mut config.agents,
                &mut config.capacity,
                &mut config.regrowth,
                &mut config.wealth,
                &mut config.trade,
                sees_least,
                sees_most,
                eats_least,
                eats_most,
                dies_first,
                dies_last,
                spice_least,
                spice_most,
                fertile_from,
                fertile_until,
                &mut config.cash,
                &mut market.rounds,
                &mut market.thrift,
                &mut government.period,
                &mut government.sales_tax,
                &mut government.wealth_tax,
                &mut government.estate_tax,
                &mut government.transfer,
                &mut government.mint,
                government.below.get_or_insert(50),
                low_rate,
                high_from,
                high_rate,
            ];
            let choice = random.below(30) as usize;
            *fields.into_iter().nth(choice).expect("thirty fields") = value;
            let [low_rate, high_from, high_rate] = brackets;
            government.income_tax = vec![[0, low_rate], [high_from, high_rate]];
        }
        // Also reach settings that contradict each other.
        if random.below(4) == 0 {
            case.config.spice = None;
        }
        if random.below(4) == 0 {
            case.config.fertility = None;
        }
        if random.below(4) == 0 {
            case.config.market = None;
        }
        if random.below(4) == 0 {
            case.config.government = None;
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
        for _ in 0..random.below(24) {
            simulation.step(0).expect("no shock");
        }
        let original = simulation.snapshot();
        let agents_start =
            Self::HEADER_BYTES + 4 * simulation.land().iter().map(Vec::len).sum::<usize>();
        let mut bytes = original[..original.len() - blake3::OUT_LEN].to_vec();
        for _ in 0..random.within(1, 3) {
            let length = u32::try_from(bytes.len()).expect("small worlds");
            let at = random.below(length) as usize;
            // Half of the damage goes to the header, a small part of the bytes.
            let at = if random.below(2) == 0 { at % Self::HEADER_BYTES } else { at };
            let word = at / 4 * 4;
            match random.below(10) {
                // A small number in any agent's field is more often plausible than a boundary.
                8 | 9 => {
                    let agents = bytes.len().saturating_sub(agents_start) / Self::AGENT_BYTES;
                    if let Some(last) = u32::try_from(agents).expect("small worlds").checked_sub(1)
                    {
                        let agent = random.within(0, last) as usize * Self::AGENT_BYTES;
                        let field = random.below(19) as usize * 4;
                        let target = agents_start + agent + field;
                        let value = random.below(48);
                        bytes[target..target + 4].copy_from_slice(&value.to_le_bytes());
                    }
                }
                0 => bytes[at] ^= 1 << random.below(8),
                1 => bytes.truncate(at.max(1)),
                2 => bytes.extend_from_slice(&[0; Self::AGENT_BYTES]),
                // Repeat the previous agent's field, or erase a wealth.
                3 if word >= Self::AGENT_BYTES && word + 4 <= bytes.len() => {
                    bytes.copy_within(word - Self::AGENT_BYTES..word - Self::AGENT_BYTES + 4, word);
                }
                // Copy one setting over another, or move the treasury.
                4 if random.below(2) == 0 => {
                    let from = random.below(56) as usize * 4;
                    let to = random.below(56) as usize * 4;
                    if from.max(to) + 4 <= bytes.len() {
                        bytes.copy_within(from..from + 4, to);
                    }
                }
                4 => bytes.iter_mut().skip(word).take(8).for_each(|byte| *byte = 0),
                _ => {
                    let value = Self::BOUNDARIES[random.below(20) as usize];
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
            Self::is_possible(&restored);
            Self::live(&mut restored, random);
        }
    }

    /// What must hold in any state the engine could have reached.
    fn is_possible(simulation: &Simulation) {
        let (config, agents) = (simulation.config(), simulation.agents());
        assert!(
            agents.is_sorted_by(|a, b| a.id < b.id && a.born <= b.born),
            "identities do not follow births"
        );
        for agent in agents {
            assert!(agent.wealth[0] > 0, "the starved were restored");
            assert_eq!(agent.wealth[1] > 0, config.spice.is_some(), "spice out of place");
            assert_eq!(agent.origin.is_none(), agent.id < config.agents, "a founder has parents");
            if let Some(Origin { parents: [a, b], .. }) = agent.origin {
                assert!(a != b && a < agent.id && b < agent.id, "impossible parents");
            }
        }
        let cells = u128::from(config.width) * u128::from(config.height);
        let grown = cells * u128::from(config.capacity) * (u128::from(simulation.tick()) + 1);
        let source = grown + u128::from(config.agents) * u128::from(config.wealth);
        for good in 0..2 {
            let held: u128 = agents.iter().map(|agent| u128::from(agent.wealth[good])).sum();
            assert!(held <= source, "goods came from nowhere");
        }
        let government = config.government.as_ref();
        let minted =
            government.map_or(0, |g| u128::from(g.mint) * u128::from(simulation.tick() / g.period));
        let money = minted + u128::from(config.agents) * u128::from(config.cash);
        let held: u128 = agents.iter().map(|agent| u128::from(agent.cash)).sum();
        assert!(held + u128::from(simulation.treasury()) <= money, "money came from nowhere");
        assert!(government.is_some() || simulation.treasury() == 0, "nobody owns the treasury");
        let assessed = government.is_none_or(|g| simulation.tick().is_multiple_of(g.period));
        if assessed || config.market.is_none() {
            assert!(agents.iter().all(|agent| agent.income == 0), "impossible income");
        }
    }

    fn experiment(case: &mut Case, random: &mut Random) {
        let mut text = Self::CORPUS[random.below(8) as usize].as_bytes().to_vec();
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
                    let value = Self::BOUNDARIES[random.below(20) as usize].to_string();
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

    fn act(random: &mut Random) -> Action {
        let mut value = || match random.below(8) {
            0..5 => None,
            5 => Some(Self::BOUNDARIES[random.below(20) as usize]),
            _ => Some(random.below(24)),
        };
        Action { path: value(), thrift: value(), markup: value() }
    }

    /// The engine audits itself on every step; surviving a few is the check. Hostile actions must
    /// be refused without a trace or leave a possible state.
    fn live(simulation: &mut Simulation, random: &mut Random) {
        for _ in 0..4 {
            let actions: Vec<_> = simulation.agents().iter().map(|_| Self::act(random)).collect();
            let before = simulation.fingerprint();
            if simulation.act(0, &actions).is_ok() {
                Self::is_possible(simulation);
            } else {
                assert_eq!(simulation.fingerprint(), before, "a refused tick left a trace");
            }
            let shock = random.within(0, simulation.config().capacity);
            if simulation.step(shock).is_err() {
                // Only a restored clock or identity counter near its end refuses.
                assert!(simulation.tick() > 1 << 5, "a fresh world refused a valid step");
            }
        }
    }
}
