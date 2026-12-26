use std::path::Path;

use serde_json::json;
use sugarscape_classics::{Colony, Sugarscape};
use sugarscape_dst::{Case, Random};
use sugarscape_engine::{
    Action, Alone, Config, Franchise, Government, Origin, Simulation, Ties, Vote,
};
use sugarscape_experiments::{Calibration, Experiment};

/// Inputs that arrive from outside the program.
#[derive(Debug)]
pub struct Targets;

impl Targets {
    /// Values next to the limits and to the ends of the integer types.
    const BOUNDARIES: [u32; 27] = [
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
        Config::FIRMS_MAX + 1,
        Config::CAPITAL_MAX,
        Config::PRODUCTIVITY_MAX,
        Config::PRODUCTIVITY_MAX + 1,
        Config::RESERVE_MAX,
        Config::LEVERAGE_MAX,
        Government::WHOLE - 1,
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
    const AGENT_BYTES: usize = 84;
    /// Size of everything before the land.
    const HEADER_BYTES: usize = 348;
    /// Size of a firm in a snapshot.
    const FIRM_BYTES: usize = 56;
    const CALIBRATIONS: [&str; 2] = [
        include_str!("../../../calibration/recovery.toml"),
        include_str!("../../../calibration/united-states.toml"),
    ];
    const CORPUS: [&str; 15] = [
        include_str!("../../../experiments/inequality.toml"),
        include_str!("../../../experiments/geography.toml"),
        include_str!("../../../experiments/drought.toml"),
        include_str!("../../../experiments/scarcity.toml"),
        include_str!("../../../experiments/trade.toml"),
        include_str!("../../../experiments/inheritance.toml"),
        include_str!("../../../experiments/ubi.toml"),
        include_str!("../../../experiments/funding.toml"),
        include_str!("../../../experiments/credit.toml"),
        include_str!("../../../experiments/automation.toml"),
        include_str!("../../../experiments/governance.toml"),
        include_str!("../../../experiments/competition.toml"),
        include_str!("../../../experiments/reform.toml"),
        include_str!("../../../experiments/saving.toml"),
        include_str!("../../../experiments/materials.toml"),
    ];

    /// Attack each target once.
    pub fn run(case: &mut Case, random: &mut Random) {
        Self::snapshot(case, random);
        Self::experiment(case, random);
        Self::calibration(case, random);
        Self::config(case, random);
        Self::colony(case, random);
    }

    /// Settings of the book's sugarscape, as TOML and Python deliver them: accepted exactly when
    /// within the documented limits, and then able to run.
    fn colony(case: &mut Case, random: &mut Random) {
        let cells = Sugarscape::SIDE * Sugarscape::SIDE;
        let boundaries = [
            0,
            1,
            2,
            4,
            Colony::VISION_MAX,
            Colony::VISION_MAX + 1,
            Colony::GROWBACK_MAX + 1,
            Colony::METABOLISM_MAX,
            Colony::METABOLISM_MAX + 1,
            Colony::ENDOWMENT_MAX,
            Colony::ENDOWMENT_MAX + 1,
            Colony::LIFESPAN_MAX + 1,
            cells,
            cells + 1,
            u32::MAX,
        ];
        let mut fields = [250, 1, 6, 1, 4, 5, 25, 60, 100, 1];
        for _ in 0..random.within(1, 3) {
            fields[random.below(10) as usize] = boundaries[random.below(15) as usize];
        }
        let [people, sees, far, eats, most, poor, rich, young, old, growback] = fields;
        let mut input = json!({
            "people": people,
            "vision": [sees, far],
            "metabolism": [eats, most],
            "endowment": [poor, rich],
            "lifespan": [young, old],
            "growback": growback,
        });
        let settings = input.as_object_mut().expect("an object");
        let is_mortal = random.below(3) > 0;
        if !is_mortal {
            settings.remove("lifespan");
        }
        let is_grown = random.below(3) > 0;
        if !is_grown {
            settings.remove("growback");
        }
        case.input = json!({ "target": "colony", "settings": input });
        let range = |low: u32, high: u32, least: u32, limit: u32| {
            least <= low && low <= high && high <= limit
        };
        let valid = (1..=cells).contains(&people)
            && range(sees, far, 1, Colony::VISION_MAX)
            && range(eats, most, 1, Colony::METABOLISM_MAX)
            && range(poor, rich, 0, Colony::ENDOWMENT_MAX)
            && (!is_mortal || range(young, old, 1, Colony::LIFESPAN_MAX))
            && (!is_grown || (1..=Colony::GROWBACK_MAX).contains(&growback));
        let colony: Colony = serde_json::from_value(input).expect("well-formed settings");
        match Sugarscape::new(colony, case.config.seed) {
            Ok(mut scape) => {
                assert!(valid, "{colony:?} was accepted");
                for _ in 0..3 {
                    scape.step();
                }
            }
            Err(_) => assert!(!valid, "{colony:?} was refused"),
        }
    }

    fn config(case: &mut Case, random: &mut Random) {
        for _ in 0..random.within(1, 3) {
            let value = Self::BOUNDARIES[random.below(27) as usize];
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
            let industry = config.industry.get_or_insert_default();
            let credit = config.credit.get_or_insert_default();
            let mut vote = government.vote.unwrap_or(Vote { step: 100, by: Franchise::Person });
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
                &mut industry.firms,
                &mut industry.cash,
                &mut industry.capital,
                &mut industry.productivity,
                &mut industry.depreciation,
                &mut industry.automation,
                &mut industry.arrival,
                &mut industry.adjustment,
                &mut industry.patience,
                &mut industry.entrants,
                &mut industry.materials,
                &mut credit.reserve,
                &mut credit.leverage,
                &mut credit.interest,
                &mut credit.collateral,
                &mut credit.saving,
                &mut credit.deposit_rate,
                &mut vote.step,
            ];
            let choice = random.below(48) as usize;
            *fields.into_iter().nth(choice).expect("forty-eight fields") = value;
            let [low_rate, high_from, high_rate] = brackets;
            government.income_tax = vec![[0, low_rate], [high_from, high_rate]];
            government.vote = (random.below(4) == 0).then_some(vote);
            if government.vote.is_some() && random.below(4) > 0 {
                government.income_tax.truncate(1);
            }
        }
        Self::remove(&mut case.config, random);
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

    /// Also reach settings that contradict each other.
    fn remove(config: &mut Config, random: &mut Random) {
        let mut is_kept = || random.below(4) > 0;
        config.spice = config.spice.filter(|_| is_kept());
        config.fertility = config.fertility.filter(|_| is_kept());
        config.market = config.market.filter(|_| is_kept());
        config.government = config.government.take().filter(|_| is_kept());
        config.industry = config.industry.filter(|_| is_kept());
        config.credit = config.credit.filter(|_| is_kept());
        config.mixed_ages ^= !is_kept();
        config.ties = if is_kept() { config.ties } else { Ties::Index };
    }

    fn snapshot(case: &mut Case, random: &mut Random) {
        let mut simulation = Simulation::new(case.config.clone()).expect("drawn within the limits");
        for _ in 0..random.below(24) {
            simulation.step(0).expect("no shock");
        }
        let original = simulation.snapshot();
        let agents_start =
            Self::HEADER_BYTES + 4 * simulation.land().iter().map(Vec::len).sum::<usize>();
        let firms_start = agents_start + Self::AGENT_BYTES * simulation.agents().len();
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
                    let (start, end, size) = if random.below(2) == 0 {
                        (agents_start, firms_start, Self::AGENT_BYTES)
                    } else {
                        (firms_start, bytes.len(), Self::FIRM_BYTES)
                    };
                    let records = bytes.len().min(end).saturating_sub(start) / size;
                    if let Some(last) = u32::try_from(records).expect("small worlds").checked_sub(1)
                    {
                        let record = random.within(0, last) as usize * size;
                        let field = u32::try_from(size / 4).expect("a small record");
                        let target = start + record + random.below(field) as usize * 4;
                        if random.below(4) == 0 {
                            // Two neighboring amounts of 64 bits, whose sum overflows.
                            let past = bytes.len().min(target + 16);
                            bytes[target..past].fill(u8::MAX);
                        } else {
                            let value = random.below(48);
                            bytes[target..target + 4].copy_from_slice(&value.to_le_bytes());
                        }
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
                    let from = random.below(87) as usize * 4;
                    let to = random.below(87) as usize * 4;
                    if from.max(to) + 4 <= bytes.len() {
                        bytes.copy_within(from..from + 4, to);
                    }
                }
                4 => bytes.iter_mut().skip(word).take(8).for_each(|byte| *byte = 0),
                _ => {
                    let value = Self::BOUNDARIES[random.below(27) as usize];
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
            agents.is_sorted_by(|a, b| a.id < b.id && (b.origin.is_none() || a.born <= b.born)),
            "identities do not follow births"
        );
        for agent in agents {
            assert!(agent.wealth[0] > 0, "the starved were restored");
            assert_eq!(agent.wealth[1] > 0, config.spice.is_some(), "spice out of place");
            assert_eq!(agent.origin.is_none(), agent.id < config.agents, "a founder has parents");
            let is_old = agent.born < 0;
            assert!(!is_old || config.mixed_ages && agent.origin.is_none(), "born too early");
            if let Some(Origin { parents: [a, b], .. }) = agent.origin {
                assert!(a != b && a < agent.id && b < agent.id, "impossible parents");
            }
        }
        let cells = u128::from(config.width) * u128::from(config.height);
        let mut grown = cells * u128::from(config.capacity) * (u128::from(simulation.tick()) + 1);
        if let Some(industry) = config.industry {
            // No crew exceeds the map, no machines exceed the limit on capital, and an
            // intervention may have lowered a productivity that once was at its limit.
            let work = cells + u128::from(Config::CAPITAL_MAX);
            let most = u128::from(Config::PRODUCTIVITY_MAX) * work.isqrt() * 65 / 10_000 + 1;
            let firms = if industry.patience > 0 { Config::FIRMS_MAX } else { industry.firms };
            grown += most * u128::from(firms) * u128::from(simulation.tick());
        }
        let source = grown + u128::from(config.agents) * u128::from(config.wealth);
        for good in 0..2 {
            let held: u128 = agents.iter().map(|agent| u128::from(agent.wealth[good])).sum();
            assert!(held <= source, "goods came from nowhere");
        }
        let government = config.government.as_ref();
        let minted =
            government.map_or(0, |g| u128::from(g.mint) * u128::from(simulation.tick() / g.period));
        let money = minted + u128::from(config.agents) * u128::from(config.cash);
        let (firms, bank) = (simulation.firms(), simulation.bank());
        let founded = config.industry.map_or(0, |i| u128::from(i.firms) * u128::from(i.cash))
            + config.credit.map_or(0, |credit| u128::from(credit.reserve));
        let owed =
            firms.iter().map(|firm| u128::from(firm.debt)).sum::<u128>() + u128::from(bank.deficit);
        let held: u128 = agents.iter().map(|agent| u128::from(agent.money())).sum::<u128>()
            + firms.iter().map(|firm| u128::from(firm.cash)).sum::<u128>()
            + u128::from(simulation.treasury())
            + u128::from(bank.vault);
        assert!(held <= money + founded + owed, "money came from nowhere");
        assert!(bank.vault == 0 || bank.deficit == 0, "a failed bank has money");
        assert!(config.credit.is_some() || owed == 0, "debt without a bank");
        let saves = config.credit.is_some_and(|credit| credit.saving > 0);
        assert!(saves || agents.iter().all(|agent| agent.deposit == 0), "a deposit nobody made");
        let industry = config.industry.unwrap_or_default();
        assert!(config.industry.is_none() || firms.len() >= industry.firms as usize, "lost firms");
        // An intervention may have lowered the leverage under which a price was paid.
        let line =
            config.credit.map_or(0, |c| u128::from(c.reserve) * u128::from(Config::LEVERAGE_MAX));
        let dearest = if industry.adjustment > 0 { 2 * (money + founded + line) + 1 } else { 0 };
        let patience = industry.patience;
        for firm in firms {
            assert!(u128::from(firm.ask) <= dearest, "a price nobody could have paid");
            let limit = if agents.is_empty() { patience + 1 } else { patience.max(1) };
            assert!(firm.idle < limit, "an owner kept a firm for too long");
            if patience > 0 && firm.owner.is_none() && firm.capital == 0 {
                let left = [firm.cash, firm.stock, firm.materials, firm.debt, firm.ask];
                assert_eq!(left, [0; 5], "a closed firm holds something");
                continue;
            }
            let is_owned = agents.iter().any(|agent| Some(agent.id) == firm.owner);
            assert_eq!(is_owned, !agents.is_empty(), "a firm without a living owner");
            assert!(firm.capital > 0, "a firm without capital");
            let uses = industry.materials > 0;
            assert!(uses || firm.materials == 0, "materials nobody needs");
        }
        assert!(government.is_some() || simulation.treasury() == 0, "nobody owns the treasury");
        let assessed = government.is_none_or(|g| simulation.tick().is_multiple_of(g.period));
        if assessed || config.market.is_none() {
            assert!(agents.iter().all(|agent| agent.income == 0), "impossible income");
        }
    }

    /// Splice, corrupt, and cut some text. False if nothing is left.
    fn mutate(text: &mut Vec<u8>, random: &mut Random) -> bool {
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
                    let value = Self::BOUNDARIES[random.below(27) as usize].to_string();
                    let digits = (a..text.len()).find(|&i| text[i].is_ascii_digit()).unwrap_or(a);
                    text.splice(digits..=digits, value.into_bytes());
                }
            }
            if text.is_empty() {
                return false;
            }
        }
        true
    }

    /// Calibration files read a data file next to them, and must refuse what they cannot run.
    fn calibration(case: &mut Case, random: &mut Random) {
        let mut text = Self::CALIBRATIONS[random.below(2) as usize].as_bytes().to_vec();
        if !Self::mutate(&mut text, random) {
            return;
        }
        let text = String::from_utf8_lossy(&text);
        case.input = json!({ "target": "calibration", "text": text });
        let directory = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../calibration"));
        let _ = Calibration::parse(&text, directory);
    }

    fn experiment(case: &mut Case, random: &mut Random) {
        let mut text = Self::CORPUS[random.below(15) as usize].as_bytes().to_vec();
        if !Self::mutate(&mut text, random) {
            return;
        }
        let text = String::from_utf8_lossy(&text);
        case.input = json!({ "target": "experiment", "text": text });
        if let Ok(experiment) = Experiment::parse(&text) {
            assert!(!experiment.arms.is_empty() && experiment.arms.len() <= Experiment::ARMS_MAX);
            for arm in &experiment.arms {
                assert!(arm.config.validate().is_ok(), "an accepted arm cannot run");
                assert!(!arm.name.contains(['/', '\\', '.']), "a name escapes its directory");
            }
            Self::intervene(&experiment);
        }
    }

    /// A running world must take on every change that an accepted file brings, in its order.
    fn intervene(experiment: &Experiment) {
        for arm in &experiment.arms {
            let Config { width, height, .. } = arm.config;
            let is_small = u64::from(width) * u64::from(height) <= Self::CELLS_MAX;
            if !is_small || arm.interventions.is_empty() {
                continue;
            }
            let mut simulation = Simulation::new(arm.config.clone()).expect("an accepted world");
            for change in &arm.interventions {
                simulation.intervene(&change.intervention).expect("a change that may follow");
            }
        }
    }

    fn act(random: &mut Random) -> Action {
        let mut value = || match random.below(8) {
            0..5 => None,
            5 => Some(Self::BOUNDARIES[random.below(27) as usize]),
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
            if simulation.act(0, &actions, &Alone).is_ok() {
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
