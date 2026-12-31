use std::fs;
use std::io::Write as _;
use std::panic::catch_unwind;
use std::path::Path;
use std::process::ExitCode;

use parquet::file::reader::{FileReader as _, SerializedFileReader};
use serde_json::Value;
use sugarscape_engine::{Agent, Config, Flows, Government, Intervention, Origin, Simulation};
use sugarscape_experiments::{Experiment, Manifest, Timed};
use sugarscape_metrics::{Metrics, Paired, Values};
use sugarscape_view::Frame;

use crate::Program;

/// Everything a user can do, done.
#[derive(Debug)]
pub struct Scenarios;

const DESIGN: &str = r#"
version = 1
name = "study"
ticks = 25
seed = 7
replications = 5
checkpoint = 10

[world]
width = 20
height = 15
agents = 60
wealth = 8
metabolism = [1, 2]
spice = [1, 2]
trade = 5
lifespan = [10, 30]
fertility = [2, 20]
inheritance = true
cash = 500
market = { rounds = 3, thrift = 2 }

[world.government]
period = 5
sales_tax = 500
income_tax = [[0, 1000]]
wealth_tax = 100
estate_tax = 2000
transfer = 300
mint = 1000
vote = { step = 500, by = "person" }

[world.industry]
firms = 4
cash = 100
capital = 60
automation = 500
arrival = 12
adjustment = 1000
patience = 4
materials = 2000
entrants = 2

[world.credit]
reserve = 4000
leverage = 3
interest = 900
saving = 4000
deposit_rate = 30

[[arms]]
name = "control"

[[arms]]
name = "shocked"
shocks = [{ tick = 12, amount = 4 }, { tick = 13, amount = 2 }]
"#;

/// A small world whose truth is known. Cash does nothing without a market, so no moment can tell it.
const CALIBRATION: &str = r#"
version = 1
name = "tiny"
ticks = 200
settle = 100
every = 2
seed = 1
replications = 12
design = 8
starts = 2

[world]
width = 25
height = 25
agents = 100
mixed_ages = true
inheritance = true
lifespan = [30, 60]
fertility = [10, 30]
cash = 10

[truth]
seed = 100
replications = 16
values = { "lifespan.0" = 30, "fertility.1" = 30, "cash" = 50 }

[[parameters]]
setting = "lifespan.0"
low = 20
high = 50

[[parameters]]
setting = "fertility.1"
low = 15
high = 45

[[parameters]]
setting = "cash"
low = 1
high = 100

[[moments]]
metric = "death_rate"

[[moments]]
metric = "top_tenth_share"

[[moments]]
metric = "bottom_half_share"

[[moments]]
metric = "population"
held_out = true
"#;

impl Scenarios {
    const ALL: [(&str, fn()); 16] = [
        ("workers", Self::workers_do_not_change_results),
        ("parquet", Self::parquet_agrees_with_the_engine),
        ("branch", Self::branching_equals_running_straight),
        ("reform", Self::arms_can_change_policy_at_the_branch),
        ("view", Self::watching_follows_the_study),
        ("nested", Self::nested_branches_replay),
        ("replay", Self::replay_locates_divergence),
        ("record", Self::studies_validate_and_reproduce),
        ("sweep", Self::sweep_covers_every_combination),
        ("refusals", Self::bad_input_is_refused_without_traces),
        ("statistics", Self::statistics_match_hand_calculations),
        ("indicators", Self::indicators_match_hand_calculations),
        ("classics", Self::published_models_agree_with_theory),
        ("sugarscape", Self::sugarscape_reproduces_the_book),
        ("tracing", Self::traces_and_benchmarks_are_structured),
        ("calibration", Self::calibration_recovers_its_own_truth),
    ];

    /// Run the scenarios whose name contains the filter.
    pub fn run(filter: &str) -> ExitCode {
        let chosen: Vec<_> = Self::ALL.iter().filter(|(name, _)| name.contains(filter)).collect();
        let mut passed = 0;
        for (name, scenario) in &chosen {
            let ok = catch_unwind(scenario).is_ok();
            passed += usize::from(ok);
            let _ = writeln!(std::io::stdout(), "{} {name}", if ok { "ok  " } else { "FAIL" });
        }
        let _ = writeln!(std::io::stdout(), "{passed} of {} scenarios passed", chosen.len());
        if passed == chosen.len() && passed > 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE }
    }

    fn design(program: &Program, text: &str) {
        fs::write(program.directory.join("design.toml"), text).expect("a writable file");
    }

    fn workers_do_not_change_results() {
        let program = Program::new("workers");
        Self::design(&program, DESIGN);
        let one = program.succeed(&["run", "design.toml", "--out", "one", "--jobs", "1"]);
        let many = program.succeed(&["run", "design.toml", "--out", "many", "--jobs", "8"]);
        assert!(one.stdout.contains("shocked against control: 5 paired seeds"), "{}", one.stdout);
        assert_eq!(one.stdout.replace("one", "many"), many.stdout);
        // Two arms of five seeds with two files each, two manifests, the design, and the record
        // of how it ran, which names its workers.
        let results = |out: &str| {
            let mut files = program.files(out);
            files.retain(|(path, _)| !path.ends_with("study.json"));
            files
        };
        assert_eq!(program.files("one").len(), 24);
        assert!(results("one") == results("many"), "workers changed a result");

        let compared = program.succeed(&["compare", "one/study/control", "many/study/shocked"]);
        assert!(one.stdout.contains(compared.stdout.trim()), "{}", compared.stdout);
    }

    fn parquet_agrees_with_the_engine() {
        let program = Program::new("parquet");
        Self::design(&program, DESIGN);
        let _ = program.succeed(&["run", "design.toml"]);
        let arm = program.directory.join("results/study/shocked");
        let manifest = Manifest::load(&arm).expect("a manifest");
        let run = &manifest.runs[2];
        assert_eq!(run.seed, 9);

        let mut config = manifest.config.clone();
        config.seed = run.seed;
        let mut simulation = Simulation::new(config).expect("a valid world");
        let file = fs::File::open(arm.join("9.parquet")).expect("a data file");
        let reader = SerializedFileReader::new(file).expect("a Parquet file");
        let rows: Vec<_> =
            reader.get_row_iter(None).expect("rows").map(|row| row.expect("a row")).collect();
        assert_eq!(rows.len(), 25);
        let (mut events, mut receipts, mut jobs, mut loans, mut used) = (0, 0, 0, 0, 0);
        for (tick, row) in (0_u32..).zip(&rows) {
            let shock = match tick {
                12 => 4,
                13 => 2,
                _ => 0,
            };
            let flows = simulation.step(shock).expect("a valid shock");
            let read = |name: &str| {
                let (_, field) =
                    row.get_column_iter().find(|(column, _)| *column == name).expect("a column");
                field.to_string().parse::<f64>().expect("a number")
            };
            let count = |value: u64| f64::from(u32::try_from(value).expect("a small world"));
            assert!((read("tick") - f64::from(tick + 1)).abs() < 0.5);
            assert!((read("population") - count(simulation.agents().len() as u64)).abs() < 0.5);
            assert!((read("births") - f64::from(flows.births)).abs() < 0.5);
            assert!((read("deaths") - f64::from(flows.deaths)).abs() < 0.5);
            assert!((read("deals") - count(flows.deals)).abs() < 0.5);
            for (name, basket) in Self::baskets(&simulation, &flows) {
                for (good, units) in ["sugar", "spice"].into_iter().zip(basket) {
                    let column = format!("{good}_{name}");
                    assert!((read(&column) - count(units)).abs() < 0.5, "{column} at {tick}");
                }
            }
            let money = flows.money;
            for (name, amount) in Self::accounts(&simulation, &flows) {
                assert!((read(name) - count(amount)).abs() < 0.5, "{name} at {tick}");
            }
            receipts += money.sales_tax.min(money.income_tax).min(money.transferred);
            jobs += flows.employed;
            loans += money.lent;
            used += flows.used[0] + flows.used[1];
            events += u64::from(flows.births) + flows.deals + flows.sold[0] + flows.sold[1];
            if tick == 24 {
                assert_eq!(read("gini").to_bits(), run.last.gini.to_bits());
                assert_eq!(read("persistence").to_bits(), run.last.persistence.to_bits());
            }
        }
        assert!(events > 100, "the design exercises trade and births");
        assert!(receipts > 0, "the design exercises taxes and transfers");
        assert!(
            jobs > 0 && loans > 0 && used > 0,
            "the design exercises jobs, loans and materials"
        );

        let snapshot = "results/study/shocked/9.snapshot";
        let bytes = fs::read(program.directory.join(snapshot)).expect("a snapshot");
        assert!(bytes == simulation.snapshot(), "the final snapshot differs");
        let seen = program.succeed(&["inspect", snapshot]).stdout;
        let seen: Value = serde_json::from_str(&seen).expect("JSON");
        assert_eq!(seen["fingerprint"], simulation.fingerprint());
        assert_eq!(seen["population"], simulation.agents().len());
    }

    /// Columns that come once per good.
    fn baskets(simulation: &Simulation, flows: &Flows) -> Vec<(&'static str, [u64; 2])> {
        let land = |good: usize| simulation.land()[good].iter().map(|&u| u64::from(u)).sum();
        vec![
            ("available", [land(0), land(1)]),
            ("harvested", flows.harvested),
            ("consumed", flows.consumed),
            ("expired", flows.expired),
            ("regenerated", flows.regenerated),
            ("destroyed", flows.destroyed),
            ("inherited", flows.inherited),
            ("traded", flows.traded),
            ("endowed", flows.endowed),
            ("sold", flows.sold),
            ("revenue", flows.revenue),
            ("produced", flows.produced),
            ("supplied", flows.supplied),
            ("invested", flows.invested),
            ("staked", flows.staked),
            ("refunded", flows.refunded),
        ]
    }

    /// Columns of money, firms, and the bank.
    fn accounts(simulation: &Simulation, flows: &Flows) -> Vec<(&'static str, u64)> {
        let money = flows.money;
        vec![
            ("treasury", simulation.treasury()),
            ("sales_tax", money.sales_tax),
            ("income_tax", money.income_tax),
            ("wealth_tax", money.wealth_tax),
            ("estate_tax", money.estate_tax),
            ("escheated", money.escheated),
            ("transferred", money.transferred),
            ("issued", money.issued),
            ("uncollected", money.uncollected),
            ("shortfall", money.shortfall),
            ("wages", money.wages),
            ("takings", money.takings),
            ("dividends", money.dividends),
            ("interest", money.interest),
            ("distributed", money.distributed),
            ("lent", money.lent),
            ("repaid", money.repaid),
            ("covered", money.covered),
            ("defaulted", money.defaulted),
            ("staked", money.staked),
            ("refunded", money.refunded),
            ("worn", flows.worn),
            ("scrapped", flows.scrapped),
            ("founded", flows.founded.into()),
            ("closed", flows.closed.into()),
            ("firms", simulation.firms().iter().filter(|firm| firm.owner.is_some()).count() as u64),
            ("employed", flows.employed.into()),
            ("bankruptcies", flows.bankruptcies.into()),
            ("vault", simulation.bank().vault),
            ("deficit", simulation.bank().deficit),
            ("tills", simulation.firms().iter().map(|firm| firm.cash).sum()),
            ("capital", simulation.firms().iter().map(|firm| firm.capital).sum()),
            ("debt", simulation.firms().iter().map(|firm| firm.debt).sum()),
            ("sugar_stocks", simulation.firms().iter().step_by(2).map(|firm| firm.stock).sum()),
        ]
    }

    fn branching_equals_running_straight() {
        let program = Program::new("branch");
        for (branch, out) in [(0, "straight"), (7, "seven"), (10, "ten")] {
            Self::design(&program, &format!("branch = {branch}\n{DESIGN}"));
            let _ = program.succeed(&["run", "design.toml", "--out", out]);
        }
        let results = |out: &str| {
            let mut files = program.files(out);
            // These two record the branch point itself.
            files.retain(|(path, _)| path.extension().is_some_and(|e| e != "json" && e != "toml"));
            files
        };
        assert_eq!(results("straight").len(), 20);
        for out in ["seven", "ten"] {
            assert!(results("straight") == results(out), "branching at {out} changed a result");
            let load =
                |out: &str| Manifest::load(&program.directory.join(out).join("study/shocked"));
            let (straight, branched) = (load("straight"), load(out));
            assert_eq!(straight.expect("a manifest").runs, branched.expect("a manifest").runs);
            let _ = program.succeed(&["replay", &format!("{out}/study/shocked")]);
        }
    }

    fn arms_can_change_policy_at_the_branch() {
        let program = Program::new("reform");
        let unvoted = DESIGN.replace("vote = { step = 500, by = \"person\" }\n", "");
        let reform = "[[arms]]\nname = \"reform\"\n\
             world = { \"government.transfer\" = 900, \"government.sales_tax\" = 0 }\n";
        let branched = |reform: &str| format!("branch = 12\n{unvoted}{reform}");
        Self::design(&program, &branched(reform));
        let _ = program.succeed(&["run", "design.toml"]);

        // The same reform by hand: twelve ticks of the control, then another policy.
        let load = |arm: &str| {
            Manifest::load(&program.directory.join("results/study").join(arm)).expect("a manifest")
        };
        let (control, reformed) = (load("control"), load("reform"));
        assert_eq!(control.interventions, []);
        assert_eq!(reformed.config, control.config, "a branched arm lives in the control's world");
        let old = control.config.government.clone().expect("a government");
        let new = Government { transfer: 900, sales_tax: 0, ..old };
        let policy = Timed { tick: 12, intervention: Intervention::Policy(new.clone()) };
        assert_eq!(reformed.interventions, [policy], "other settings stay");
        for run in &reformed.runs {
            let changes = [(12, Intervention::Policy(new.clone()))];
            let simulation = Self::straight(&control.config, run.seed, 25, &changes);
            let file = format!("results/study/reform/{}.snapshot", run.seed);
            let bytes = fs::read(program.directory.join(file)).expect("a snapshot");
            assert!(bytes == simulation.snapshot(), "seed {} took another course", run.seed);
        }
        assert!(control.runs != reformed.runs, "the reform changed nothing");
        assert_eq!(control.runs[0].checkpoints[0], reformed.runs[0].checkpoints[0]);

        let _ = program.succeed(&["replay", "results/study/reform"]);
        // Without the reform the manifest tells another history.
        let path = program.directory.join("results/study/reform/manifest.json");
        let text = fs::read_to_string(&path).expect("a manifest");
        let mut manifest: Value = serde_json::from_str(&text).expect("JSON");
        manifest["interventions"] = Value::Array(Vec::new());
        fs::write(&path, manifest.to_string()).expect("writable");
        assert_eq!(program.run(&["replay", "results/study/reform"]).code, Some(1));
        // A manifest from before interventions is refused, not misread.
        manifest["founding"] = Value::Null;
        fs::write(&path, manifest.to_string()).expect("writable");
        let refused = program.run(&["replay", "results/study/reform"]);
        assert!(refused.stderr.contains("unknown field `founding`"), "{}", refused.stderr);

        // What a running world cannot take on, and a path that leads nowhere.
        for (path, value, reason) in [
            ("government.period", "3", "bind a government"),
            ("government.mint", "3", "bind a government"),
            ("wealth", "3", "wealth is structural"),
            ("industry.capital", "3", "industry.capital is structural"),
            ("credit.reserve", "3", "credit.reserve is structural"),
            ("ties", "\"index\"", "ties is structural"),
            ("wealth.most", "3", "wealth.most is not a setting"),
            ("government.tax", "3", "unknown field"),
        ] {
            let arm = format!("[[arms]]\nname = \"bad\"\nworld = {{ \"{path}\" = {value} }}\n");
            Self::design(&program, &branched(&arm));
            let refused = program.run(&["run", "design.toml", "--out", "refused"]);
            assert_eq!(refused.code, Some(1), "{path}");
            assert!(refused.stderr.contains(reason), "{path}: {}", refused.stderr);
        }
        // A vote moves the tax before the branch, so an arm cannot say what to keep.
        Self::design(&program, &format!("branch = 12\n{DESIGN}{reform}"));
        let refused = program.run(&["run", "design.toml", "--out", "refused"]);
        assert!(refused.stderr.contains("holds votes"), "{}", refused.stderr);
    }

    /// Each arm's world, stepped one tick at a time by `Arm::step` as a page that watches it does,
    /// and painted after each tick, passes through every checkpoint of the study.
    fn watching_follows_the_study() {
        let program = Program::new("view");
        let unvoted = DESIGN.replace("vote = { step = 500, by = \"person\" }\n", "");
        let reform = "[[arms]]\nname = \"reform\"\nworld = { \"government.transfer\" = 900 }\n";
        let text = format!("branch = 12\n{unvoted}{reform}");
        Self::design(&program, &text);
        let _ = program.succeed(&["run", "design.toml"]);
        let experiment = Experiment::parse(&text).expect("a design");
        let mut checkpoints = 0;
        for arm in &experiment.arms {
            let path = program.directory.join("results/study").join(&arm.name);
            let manifest = Manifest::load(&path).expect("a manifest");
            for run in &manifest.runs {
                let config = Config { seed: run.seed, ..arm.config.clone() };
                let mut simulation = Simulation::new(config).expect("a world");
                let mut frames = Vec::new();
                for checkpoint in &run.checkpoints {
                    while simulation.tick() < checkpoint.tick {
                        let _ = arm.step(&mut simulation).expect("a step the study took");
                        frames.push(Frame::paint(&simulation, 5, Some(0)));
                    }
                    assert_eq!(simulation.fingerprint(), checkpoint.fingerprint, "{}", arm.name);
                    checkpoints += 1;
                }
                // Each frame shows its own tick: a world that moves is painted differently.
                assert!(frames.windows(2).any(|pair| pair[0] != pair[1]), "{}", arm.name);
            }
        }
        // Three arms of five seeds, with checkpoints at 10, 20, and 25.
        assert_eq!(checkpoints, 45);
    }

    /// A world that runs from tick zero and takes on each change at its tick.
    fn straight(
        config: &Config,
        seed: u64,
        ticks: u32,
        changes: &[(u32, Intervention)],
    ) -> Simulation {
        let mut simulation = Simulation::new(Config { seed, ..config.clone() }).expect("a world");
        for tick in 0..ticks {
            for (_, change) in changes.iter().filter(|(at, _)| *at == tick) {
                let _ = simulation.intervene(change).expect("a change the world can take");
            }
            let _ = simulation.step(0).expect("a valid step");
        }
        simulation
    }

    /// Arms that agree up to a tick share their past up to it, however deep the branches nest, and
    /// each replays from tick zero.
    fn nested_branches_replay() {
        let program = Program::new("nested");
        let unvoted = DESIGN.replace("vote = { step = 500, by = \"person\" }\n", "");
        let (world, _) = unvoted.split_once("[[arms]]").expect("arms");
        let arms = r#"
[[arms]]
name = "control"

[[arms]]
name = "ruin"
interventions = [{ tick = 12, destroy_capital = 5000 }]

[[arms]]
name = "ruin-cheap"
interventions = [
    { tick = 12, destroy_capital = 5000 },
    { tick = 18, world = { "credit.interest" = 100, "industry.productivity" = 20000 } },
]

[[arms]]
name = "ruin-cheap-heirless"
interventions = [
    { tick = 12, destroy_capital = 5000 },
    { tick = 18, world = { "credit.interest" = 100, "industry.productivity" = 20000 } },
    { tick = 21, world = { inheritance = false, regrowth = 2, trade = 0, "industry.entrants" = 3 } },
]
"#;
        for (branch, out) in [(0, "straight"), (12, "branched")] {
            Self::design(&program, &format!("branch = {branch}\n{world}{arms}"));
            let _ = program.succeed(&["run", "design.toml", "--out", out]);
        }
        let results = |out: &str| {
            let mut files = program.files(out);
            files.retain(|(path, _)| path.extension().is_some_and(|e| e != "json" && e != "toml"));
            files
        };
        assert_eq!(results("straight").len(), 40);
        assert!(results("straight") == results("branched"), "sharing a past changed a result");

        let ruin = Intervention::Destruction(5000);
        let cheap = [
            Intervention::Productivity(20000),
            Intervention::Lending { leverage: 3, interest: 100, collateral: 5000 },
        ];
        let heirless = [
            Intervention::Inheritance(false),
            Intervention::Regrowth(2),
            Intervention::Trade(0),
            Intervention::Entry(3),
        ];
        let deepest: Vec<(u32, Intervention)> = std::iter::once((12, ruin))
            .chain(cheap.iter().map(|change| (18, change.clone())))
            .chain(heirless.iter().map(|change| (21, change.clone())))
            .collect();
        let manifest = |arm: &str| {
            let directory = program.directory.join("branched/study").join(arm);
            Manifest::load(&directory).expect("a manifest")
        };
        let recorded: Vec<(u32, Intervention)> = manifest("ruin-cheap-heirless")
            .interventions
            .into_iter()
            .map(|change| (change.tick, change.intervention))
            .collect();
        assert_eq!(recorded, deepest, "the manifest names every change");
        for run in &manifest("ruin-cheap-heirless").runs {
            let simulation = Self::straight(&manifest("control").config, run.seed, 25, &deepest);
            let file = format!("branched/study/ruin-cheap-heirless/{}.snapshot", run.seed);
            let bytes = fs::read(program.directory.join(file)).expect("a snapshot");
            assert!(bytes == simulation.snapshot(), "seed {} took another course", run.seed);
        }
        let fingerprints = |arm: &str| manifest(arm).runs[0].checkpoints.clone();
        assert_eq!(fingerprints("control")[0], fingerprints("ruin")[0], "shared until tick 12");
        assert!(fingerprints("control")[1] != fingerprints("ruin")[1], "the ruin did nothing");
        for arm in ["control", "ruin", "ruin-cheap", "ruin-cheap-heirless"] {
            let _ = program.succeed(&["replay", &format!("branched/study/{arm}")]);
        }

        // Changes that need a new world are refused with the reason, and so is a ruin of firms
        // that do not exist.
        for (change, reason) in [
            ("{ tick = 14, world = { capacity = 9 } }", "capacity is structural"),
            ("{ tick = 30, destroy_capital = 10 }", "outside the branch and the last tick"),
            ("{ tick = 3, destroy_capital = 10 }", "outside the branch and the last tick"),
            ("{ tick = 14, destroy_capital = 10001 }", "at most 10000"),
            ("{ tick = 14, world = { regrowth = 0 } }", "regrowth must be in 1..=capacity"),
        ] {
            let arm = format!("[[arms]]\nname = \"bad\"\ninterventions = [{change}]\n");
            Self::design(&program, &format!("branch = 12\n{world}{arm}"));
            let refused = program.run(&["run", "design.toml", "--out", "refused"]);
            assert_eq!(refused.code, Some(1), "{change}");
            assert!(refused.stderr.contains(reason), "{change}: {}", refused.stderr);
        }
    }

    fn replay_locates_divergence() {
        let program = Program::new("replay");
        Self::design(&program, DESIGN);
        let _ = program.succeed(&["run", "design.toml"]);
        let arm = "results/study/shocked";
        let replayed = program.succeed(&["replay", arm]);
        assert_eq!(replayed.stdout, "5 runs of 25 ticks reproduced\n");

        let path = program.directory.join(arm).join("manifest.json");
        let honest = fs::read_to_string(&path).expect("a manifest");
        fs::write(&path, honest.replace("\"tick\": 12", "\"tick\": 11")).expect("writable");
        let diverged = program.run(&["replay", arm]);
        assert_eq!(diverged.code, Some(1));
        assert!(diverged.stderr.contains("seed 7 diverges after tick 10, by tick 20"));
        assert!(diverged.stderr.contains(r#""level":"ERROR""#), "{}", diverged.stderr);
    }

    fn studies_validate_and_reproduce() {
        // The file, its new contents or none, whether to rehash, the command, and its complaint.
        type Tamper<'a> = (&'a str, Option<Vec<u8>>, bool, &'a str, &'a str);
        let program = Program::new("record");
        Self::design(&program, DESIGN);
        let _ = program.succeed(&["run", "design.toml", "--out", "honest"]);
        let validated = program.succeed(&["validate", "honest/study"]);
        assert_eq!(
            validated.stdout,
            "2 arms of 5 seeds agree with their record and with one another\n"
        );
        let reproduced = program.succeed(&["reproduce", "honest/study", "--jobs", "1"]);
        assert_eq!(reproduced.stdout, "23 files reproduced\n");
        let record: Value = serde_json::from_slice(
            &fs::read(program.directory.join("honest/study/study.json")).expect("a record"),
        )
        .expect("JSON");
        assert_eq!(record["command"], "sugarscape run design.toml --out honest");
        assert_eq!(record["checks"][1], "sugarscape reproduce honest/study");

        // Each change is made to a fresh copy. Those marked `true` also rehash the record, as
        // someone covering their tracks would.
        let copy = |name: &str| fs::read(program.directory.join("honest/study").join(name));
        let parquet = copy("control/8.parquet").expect("a table");
        let snapshot = copy("control/8.snapshot").expect("a state");
        let manifest = String::from_utf8(copy("shocked/manifest.json").expect("a manifest"));
        let manifest = manifest.expect("text");
        let fingerprint = manifest.split("\"fingerprint\": \"").nth(1).expect("a fingerprint");
        let fingerprint = &fingerprint[..64];
        let flipped = {
            let mut bytes = copy("control/7.parquet").expect("a table");
            bytes[40] ^= 1;
            bytes
        };
        let cases: [Tamper<'_>; 8] = [
            (
                "control/7.parquet",
                Some(flipped),
                false,
                "validate",
                "control/7.parquet has changed",
            ),
            (
                "control/notes.txt",
                Some(b"mine".to_vec()),
                false,
                "validate",
                "control/notes.txt is not part",
            ),
            ("shocked/8.snapshot", None, false, "validate", "shocked/8.snapshot is missing"),
            (
                "shocked/manifest.json",
                Some(manifest.replacen("\"tick\": 12", "\"tick\": 11", 1).into_bytes()),
                true,
                "validate",
                "shocked/manifest.json: shocks differs from experiment.toml",
            ),
            (
                "control/7.parquet",
                Some(parquet),
                true,
                "validate",
                "control, seed 7: the table has 25 rows, or its last",
            ),
            (
                "control/7.snapshot",
                Some(snapshot),
                true,
                "validate",
                "control, seed 7: the final state is not",
            ),
            (
                "experiment.toml",
                Some(DESIGN.replace("replications = 5", "replications = 4").into_bytes()),
                true,
                "validate",
                "control/11.parquet is not a file of experiment study",
            ),
            (
                // Only the last fingerprint of a run can be checked without simulating.
                "shocked/manifest.json",
                Some(manifest.replacen(fingerprint, &"0".repeat(64), 1).into_bytes()),
                true,
                "reproduce",
                "shocked/manifest.json differs when the experiment runs again",
            ),
        ];
        for (index, (name, contents, rehash, command, reason)) in cases.into_iter().enumerate() {
            let out = format!("tampered{index}");
            let _ = program.succeed(&["run", "design.toml", "--out", &out]);
            let study = format!("{out}/study");
            Self::tamper(&program.directory.join(&study), name, contents.as_deref(), rehash);
            if command == "reproduce" {
                let _ = program.succeed(&["validate", &study]);
            }
            let refused = program.run(&[command, &study]);
            assert_eq!(refused.code, Some(1), "{name}: {}", refused.stdout);
            assert!(refused.stderr.contains(reason), "{name}: {}", refused.stderr);
        }
    }

    /// Replace or remove a file of a study, and perhaps rehash it in the record.
    fn tamper(study: &Path, name: &str, contents: Option<&[u8]>, rehash: bool) {
        match contents {
            Some(bytes) => fs::write(study.join(name), bytes).expect("writable"),
            None => fs::remove_file(study.join(name)).expect("removable"),
        }
        if rehash {
            let path = study.join("study.json");
            let mut record: Value =
                serde_json::from_slice(&fs::read(&path).expect("a record")).expect("JSON");
            let hash = blake3::hash(contents.expect("contents"));
            record["files"][name] = Value::String(hash.to_hex().to_string());
            fs::write(&path, serde_json::to_vec(&record).expect("JSON")).expect("writable");
        }
    }

    fn sweep_covers_every_combination() {
        let program = Program::new("sweep");
        let (world, _) = DESIGN.split_once("[[arms]]").expect("arms");
        let axes = "[sweep]\nvision = [[1, 1], [2, 5]]\ntorus = [true, false]\n";
        Self::design(&program, &format!("{world}{axes}"));
        let _ = program.succeed(&["sweep", "design.toml"]);
        let study = program.directory.join("results/study");
        let mut arms: Vec<String> = fs::read_dir(&study)
            .expect("results")
            .map(|entry| entry.expect("an entry").path())
            .filter(|path| path.is_dir())
            .map(|path| path.file_name().expect("a name").to_string_lossy().into_owned())
            .collect();
        arms.sort();
        let expected = [
            "base",
            "torus-false_vision-1-1",
            "torus-false_vision-2-5",
            "torus-true_vision-1-1",
            "torus-true_vision-2-5",
        ];
        assert_eq!(arms, expected);
        let manifest = Manifest::load(&study.join(expected[2])).expect("a manifest");
        assert_eq!((manifest.config.torus, manifest.config.vision), (false, [2, 5]));
        assert_eq!(manifest.config.agents, 60, "the shared world applies");
        assert_eq!(program.run(&["run", "design.toml", "--out", "other"]).code, Some(1));
    }

    fn bad_input_is_refused_without_traces() {
        let program = Program::new("refusals");
        let cases = [
            ("name = \"study\"", "name = \"../study\"", "names use only"),
            ("agents = 60", "agents = 301", "more agents than cells"),
            ("agents = 60", "agents = 60\nagnets = 1", "unknown field"),
            ("agents = 60", "agents = -1", "invalid value"),
            ("cash = 500", "cash = 0", "a market needs cash"),
            ("[[0, 1000]]", "[[0, 10001]]", "a tax rate exceeds the whole"),
            ("[[0, 1000]]", "[[0, 1000], [0, 1]]", "income tax brackets must increase"),
            ("[[0, 1000]]", "[[0, 1000], [9, 1]]", "people vote on a flat income tax"),
            ("firms = 4", "firms = 61", "more firms than founders"),
            ("entrants = 2", "entrants = 0", "entrants out of range"),
            ("reserve = 4000", "reserve = 0", "reserve out of range"),
            ("period = 5", "period = 0", "period out of range"),
            ("agents = 60", "agents = 60\nseed = 1", "set the seed at the top level"),
            ("tick = 13", "tick = 25", "shock out of range"),
            ("tick = 12", "tick = 13", "increasing ticks"),
            ("amount = 2", "amount = 5", "shock out of range"),
            ("\"shocked\"", "\"Control\"", "duplicate name"),
            ("version = 1", "version = 2", "unsupported experiment version"),
        ];
        for (from, to, reason) in cases {
            assert!(DESIGN.contains(from), "{from}");
            Self::design(&program, &DESIGN.replace(from, to));
            let refused = program.run(&["run", "design.toml"]);
            assert_eq!(refused.code, Some(1), "{to}");
            assert!(refused.stderr.contains(reason), "{to}: {}", refused.stderr);
            assert!(!program.directory.join("results").exists(), "{to} left results");
        }
        assert_eq!(program.run(&["unknown"]).code, Some(2));

        Self::design(&program, DESIGN);
        let _ = program.succeed(&["run", "design.toml"]);
        let before = program.files("results");
        assert!(program.run(&["run", "design.toml"]).stderr.contains("already exists"));
        assert!(program.files("results") == before, "a refused run changed results");

        let snapshot = program.directory.join("results/study/control/7.snapshot");
        let mut bytes = fs::read(&snapshot).expect("a snapshot");
        bytes[100] ^= 1;
        fs::write(&snapshot, bytes).expect("writable");
        let refused = program.run(&["inspect", &snapshot.to_string_lossy()]);
        assert_eq!(refused.code, Some(1));
        assert!(refused.stderr.contains("checksum mismatch"));
    }

    /// Someone of age one at tick one, with some sugar and nothing else.
    fn person(sugar: u64) -> Agent {
        Agent {
            id: 0,
            position: 0,
            vision: 1,
            metabolism: [1, 0],
            born: 0,
            lifespan: 9,
            wealth: [sugar, 0],
            cash: 0,
            deposit: 0,
            income: 0,
            origin: None,
        }
    }

    /// Statistics of people who hold only sugar, in a tick when nothing moved.
    fn measure(wealth: &[u64]) -> Metrics {
        let agents: Vec<_> = wealth.iter().copied().map(Self::person).collect();
        Metrics::measure(1, &agents, [0; 2], &Flows::default())
    }

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "{a} is not {b}");
    }

    fn statistics_match_hand_calculations() {
        let (close, person, measure) = (Self::close, Self::person, Self::measure);

        // Sorted 0 1 3 8: mean 3, median 2, pair differences 1+3+8+2+7+5 = 26 over 4 * 12.
        let row = measure(&[8, 0, 3, 1]);
        close(row.mean_wealth, 3.0);
        close(row.median_wealth, 2.0);
        close(row.gini, 26.0 / 48.0);
        close(row.bottom_half_share, 1.0 / 12.0);
        close(row.poverty_rate, 0.25);
        close(row.p10_wealth, 0.3);
        close(row.p90_wealth, 6.5);
        let (third, rest) = (1.0_f64 / 3.0, 8.0_f64 / 3.0);
        close(row.theil, (third * third.ln() + rest * rest.ln()) / 4.0);

        // One owner among three, and an odd middle split in half: (0 + 0 / 2) and (1 + 2 / 2) / 6.
        close(measure(&[0, 0, 9]).gini, 2.0 / 3.0);
        close(measure(&[3, 1, 2]).bottom_half_share, 2.0 / 6.0);
        // Equality, extremes of the integer range, and extinction.
        close(measure(&[u64::MAX; 5]).gini, 0.0);
        close(measure(&[0, 0]).gini, 0.0);
        let empty = measure(&[]);
        assert_eq!((empty.population, empty.gini, empty.p90_wealth), (0, 0.0, 0.0));
        // In memory, what does not exist is not a number: a Gini of nobody, a price of nothing.
        let rows = [measure(&[0, 0, 9]), empty];
        let read = |name: &str| match Metrics::column(name, &rows).expect("a column") {
            Values::Reals(values) => values,
            Values::Counts(_) => panic!("{name} is a statistic"),
        };
        close(read("gini")[0], 2.0 / 3.0);
        assert!(read("gini")[1].is_nan() && read("sugar_price").iter().all(|price| price.is_nan()));
        assert_eq!(Metrics::column("population", &rows), Some(Values::Counts(vec![3, 0])));
        assert_eq!(Metrics::column("happiness", &rows), None);

        // Welfare: one good counts as itself; 4 and 32 at needs 2 and 1 give (4^2 * 32)^(1/3) = 8.
        close(measure(&[8, 0, 3, 1]).welfare, 3.0);
        let trader = Agent { metabolism: [2, 1], wealth: [4, 32], ..person(0) };
        let row = Metrics::measure(1, &[trader], [0; 2], &Flows::default());
        close(row.welfare, 8.0);
        close(row.mean_wealth, 36.0);

        // Money: purses 0 and 6 differ by 6 over 2 * 6. Ten units of spice for 35 cost 3.5 each.
        let rich = Agent { cash: 6, ..person(1) };
        let flows = Flows { sold: [0, 10], revenue: [0, 35], ..Flows::default() };
        let row = Metrics::measure(1, &[person(1), rich], [0; 2], &flows);
        close(row.mean_cash, 3.0);
        close(row.cash_gini, 0.5);
        close(row.sugar_price, 0.0);
        close(row.spice_price, 3.5);
        let price = |name: &str| Metrics::column(name, std::slice::from_ref(&row));
        assert_eq!(price("spice_price"), Some(Values::Reals(vec![3.5])));
        assert!(matches!(price("sugar_price"), Some(Values::Reals(none)) if none[0].is_nan()));

        // Parents 1 2 3 4 against children 5 9 7 7, ranked 1 4 2.5 2.5: products of centered
        // ranks sum to 2.25 - 0.75, squares to 5 and 4.5. The founder is not a descendant.
        let heir = |(parents, own)| Agent {
            origin: Some(Origin { parents: [0, 1], wealth: parents }),
            ..person(own)
        };
        let mut family: Vec<_> = [(1, 5), (2, 9), (3, 7), (4, 7)].map(heir).into();
        family.push(person(1_000));
        let row = Metrics::measure(1, &family, [0; 2], &Flows::default());
        assert_eq!(row.descendants, 4);
        close(row.persistence, 1.5 / 22.5_f64.sqrt());

        // Differences 1 2 3: standard error 1 / sqrt 3, t(2) = 4.303.
        let paired = Paired::estimate(&[1.0, 2.0, 3.0]).expect("three pairs");
        close(paired.mean, 2.0);
        close(paired.margin, 4.303 / 3.0_f64.sqrt());
        assert!(Paired::estimate(&[1.0]).is_none());
        // 101 alternating pairs reach past the table: t(100) = 1.98397.
        let many: Vec<f64> = (0..101).map(|i| f64::from(i % 2)).collect();
        let paired = Paired::estimate(&many).expect("many pairs");
        let error = (50.0 * 51.0 / 101.0 / 100.0 / 101.0_f64).sqrt();
        assert!((paired.margin / error - 1.98397).abs() < 1e-4);
        // Two-sided p-values of Student's t test, as SciPy's ttest_1samp gives them.
        for (differences, p) in [
            (&[1.0, 2.0, 3.0][..], 0.074_179_900_227),
            (&[0.5, -1.0, 2.0, 3.5, 1.0], 0.185_622_454_190),
        ] {
            let found = Paired::estimate(differences).expect("pairs").p;
            assert!((found - p).abs() < 1e-9, "p = {found}, not {p}");
        }
        assert_eq!(Paired::estimate(&[2.0, 2.0]).map(|paired| paired.p), Some(0.0));
        // Holm multiplies the smallest of three by three, the next by two, and keeps the order.
        let adjusted = Paired::holm(&[0.01, 0.04, 0.03]);
        assert!(adjusted.iter().zip([0.03, 0.06, 0.06]).all(|(a, b)| (a - b).abs() < 1e-12));
    }

    fn indicators_match_hand_calculations() {
        let (close, person, measure) = (Self::close, Self::person, Self::measure);
        let row = measure(&[8, 0, 3, 1]);
        // The richest tenth of four people is 0.4 of the one with 8, and the hundredth 0.04 of him.
        close(row.top_tenth_share, 0.4 * 8.0 / 12.0);
        close(row.top_hundredth_share, 0.04 * 8.0 / 12.0);
        // Of 1 to 15, the tenth is the one with 15 and half the one with 14, out of 120.
        let row = measure(&(1..=15).collect::<Vec<_>>());
        close(row.top_tenth_share, 22.0 / 120.0);
        close(row.top_hundredth_share, 0.15 * 15.0 / 120.0);
        let row = measure(&(0..200).map(|i| u64::from(i >= 198) * 7).collect::<Vec<_>>());
        close(row.top_hundredth_share, 1.0);
        close(row.top_tenth_share, 1.0);

        // Two born and one dead among four survivors: three started the tick. One is 71 ticks old.
        let flows = Flows { births: 2, deaths: 1, ..Flows::default() };
        let mut aged: Vec<_> = [1, 2, 3, 4].map(person).into();
        aged[2].born = -70;
        let row = Metrics::measure(1, &aged, [0; 2], &flows);
        close(row.birth_rate, 2.0 / 3.0);
        close(row.death_rate, 1.0 / 3.0);
        close(row.elderly_share, 0.25);
        // Exactly 65 counts, 64 does not.
        let elderly = i32::try_from(Metrics::ELDERLY_AGE).expect("small");
        aged[2].born = 1 - elderly;
        close(Metrics::measure(1, &aged, [0; 2], &flows).elderly_share, 0.25);
        aged[2].born += 1;
        close(Metrics::measure(1, &aged, [0; 2], &flows).elderly_share, 0.0);

        // A world without births or a market gives neither a birth rate nor prices a meaning.
        let plain = Metrics::meaningful(&Config::default());
        assert!(plain.contains(&"gini") && plain.contains(&"death_rate"), "{plain:?}");
        let absent = ["birth_rate", "births", "sugar_price", "spice_harvested", "treasury", "debt"];
        assert!(absent.iter().all(|name| !plain.contains(name)), "{plain:?}");
        let fertile = Config { fertility: Some([2, 9]), ..Config::default() };
        assert!(Metrics::meaningful(&fertile).contains(&"birth_rate"));
        assert!(Metrics::names().len() > plain.len());

        let nothing = [measure(&[0, 0])];
        let shares = Metrics::column("top_tenth_share", &nothing);
        assert!(
            matches!(shares, Some(Values::Reals(none)) if none[0].is_nan()),
            "no share of nothing"
        );
    }

    fn published_models_agree_with_theory() {
        let program = Program::new("classics");
        let run = |design: &str| {
            fs::write(program.directory.join("model.toml"), design).expect("a writable file");
            program.succeed(&["classic", "model.toml"]).stdout
        };
        let read = |report: &str, outcome: &str| {
            let line = report.lines().find(|line| line.trim().starts_with(outcome));
            let value = line.and_then(|line| line.split_whitespace().nth(1)).expect("an outcome");
            value.parse::<f64>().expect("a number")
        };
        let near = |report: &str, outcome: &str, expected: f64, within: f64| {
            let found = read(report, outcome);
            assert!((found - expected).abs() < within, "{outcome}: {found}, not {expected}");
        };
        let head = "version = 1\nseed = 1\nreplications = 4\n";

        // Pooling makes every division of the money equally likely. List those of 6 units among 3.
        let mut divisions = Vec::new();
        for first in 0..=6 {
            divisions.extend((0..=6 - first).map(|second| [first, second, 6 - first - second]));
        }
        assert_eq!(divisions.len(), 28);
        let mean = |read: fn([u64; 3]) -> f64| {
            divisions.iter().map(|&money| read(money)).sum::<f64>() / 28.0
        };
        let inequality = mean(|mut money| {
            money.sort_unstable();
            Metrics::gini_of(&money)
        });
        let three = run(&format!(
            "{head}ticks = 100000\nsettle = 100\n[[arms]]\nname = \"three\"\n\
             exchange = {{ people = 3, money = 2, rule = \"pool\" }}\n"
        ));
        near(&three, "gini", inequality, 0.003);
        let penniless =
            |money: [u64; 3]| Metrics::ratio(money.map(|m| u64::from(m == 0)).iter().sum(), 3);
        near(&three, "penniless", mean(penniless), 0.003);

        // Among many people that is a geometric distribution: (1 + m) / (1 + 2m) at a mean of 4.
        let many = run(&format!(
            "{head}ticks = 600\nsettle = 100\nevery = 10\n[[arms]]\nname = \"many\"\n\
             exchange = {{ people = 5000, money = 4, rule = \"pool\" }}\n"
        ));
        near(&many, "gini", 5.0 / 9.0, 0.003);
        near(&many, "penniless", 1.0 / 5.0, 0.003);

        // Bets of 5% and a tax of 0.0025 are tau = 1, for which models/yard_sale_theory.py gives
        // 0.2984. Without the tax inequality only grows.
        let yard = |tax: u32| {
            run(&format!(
                "{head}ticks = 6000\nsettle = 2000\nevery = 50\n[[arms]]\nname = \"yard\"\n\
                 exchange = {{ people = 2000, money = 100000, rule = {{ stake = 500 }}, tax = {tax} }}\n"
            ))
        };
        near(&yard(2_500), "gini", 0.2984, 0.006);
        assert!(read(&yard(0), "gini") > 0.7);

        // Schelling: under 1.5 like neighbors per unlike one if people want a third, and far more
        // if they want half, with 40% who have no unlike neighbors at all.
        let board = |demand: &str| {
            run(&format!(
                "version = 1\nseed = 1\nreplications = 200\nticks = 100\nsettle = 99\n[[arms]]\n\
                 name = \"board\"\nsegregation = {{ rows = 13, columns = 16, people = 138, \
                 demand = {demand}, move = \"nearest\" }}\n"
            ))
        };
        let (third, half) = (board("[1, 1, 1, 1, 2, 2, 2, 2]"), board("[1, 1, 2, 2, 3, 3, 4, 4]"));
        near(&third, "like", 0.57, 0.02);
        near(&half, "like", 0.775, 0.02);
        near(&half, "apart", 0.4, 0.03);
        near(&half, "moves", 0.0, 0.01);

        let bad = [
            ("people = 1, money = 1, rule = \"pool\"", "people out of range"),
            ("people = 2, money = 0, rule = \"pool\"", "money must be positive"),
            ("people = 2, money = 1, rule = { stake = 0 }", "stake out of range"),
            ("people = 2, money = 1, rule = \"pool\", tax = 1000001", "tax out of range"),
            ("people = 2, money = 1, rule = \"pool\", tex = 1", "unknown field"),
        ];
        for (market, reason) in bad {
            let design =
                format!("{head}ticks = 1\n[[arms]]\nname = \"a\"\nexchange = {{ {market} }}\n");
            fs::write(program.directory.join("model.toml"), design).expect("a writable file");
            let refused = program.run(&["classic", "model.toml"]);
            assert_eq!(refused.code, Some(1), "{market}");
            assert!(refused.stderr.contains(reason), "{market}: {}", refused.stderr);
        }
    }

    /// Epstein and Axtell report one run of each study, so their numbers are compared with means over
    /// seeds, within about twice the spread of single runs.
    fn sugarscape_reproduces_the_book() {
        let program = Program::new("sugarscape");
        let run = |design: &str| {
            fs::write(program.directory.join("model.toml"), design).expect("a writable file");
            program.succeed(&["classic", "model.toml"]).stdout
        };
        let read = |report: &str, outcome: &str| {
            let line = report.lines().find(|line| line.trim().starts_with(outcome));
            let value = line.and_then(|line| line.split_whitespace().nth(1)).expect("an outcome");
            value.parse::<f64>().expect("a number")
        };
        let near = |report: &str, outcome: &str, expected: f64, within: f64| {
            let found = read(report, outcome);
            assert!((found - expected).abs() < within, "{outcome}: {found}, not {expected}");
        };
        let traits = "vision = [1, 6], metabolism = [1, 4], endowment = [5, 25]";

        // Figure II-4: 400 founders settle near 224, and selection lowers mean metabolism from 2.5
        // to 1.8 and raises mean vision from 3.5. The book's 4.1 is not reproduced.
        let capacity = run(&format!(
            "version = 1\nseed = 1\nreplications = 50\nticks = 500\nsettle = 499\n[[arms]]\n\
             name = \"capacity\"\nsugarscape = {{ people = 400, {traits} }}\n"
        ));
        near(&capacity, "people", 224.0, 12.0);
        near(&capacity, "metabolism", 1.8, 0.1);
        assert!(read(&capacity, "vision") > 3.6, "selection does not favor vision");

        // Animation II-4: under replacement the population stays at 250 and the Gini coefficient
        // of wealth settles near 0.503.
        let wealth = run(&format!(
            "version = 1\nseed = 1\nreplications = 20\nticks = 1000\nsettle = 500\nevery = 10\n\
             [[arms]]\nname = \"wealth\"\n\
             sugarscape = {{ people = 250, {traits}, lifespan = [60, 100] }}\n"
        ));
        near(&wealth, "people", 250.0, 1e-9);
        near(&wealth, "gini", 0.503, 0.04);

        let bad = [
            (format!("people = 2501, {traits}"), "people out of range"),
            (format!("people = 9, {traits}, growback = 5"), "growback out of range"),
            (format!("people = 9, {traits}, lifespan = [0, 1]"), "lifespan out of range"),
            (format!("people = 9, {traits}, lifespn = [60, 100]"), "unknown field"),
            (
                "people = 9, vision = [1, 25], metabolism = [1, 4], endowment = [5, 25]".into(),
                "vision out of range",
            ),
            (
                "people = 9, vision = [1, 6], metabolism = [2, 1], endowment = [5, 25]".into(),
                "metabolism out of range",
            ),
        ];
        for (settings, reason) in bad {
            let design = format!(
                "version = 1\nseed = 1\nreplications = 1\nticks = 1\n[[arms]]\nname = \"a\"\n\
                 sugarscape = {{ {settings} }}\n"
            );
            fs::write(program.directory.join("model.toml"), design).expect("a writable file");
            let refused = program.run(&["classic", "model.toml"]);
            assert_eq!(refused.code, Some(1), "{settings}");
            assert!(refused.stderr.contains(reason), "{settings}: {}", refused.stderr);
        }
    }

    fn calibration_recovers_its_own_truth() {
        let program = Program::new("calibration");
        let write = |name: &str, text: &str| {
            fs::write(program.directory.join(name), text).expect("a writable file");
        };
        write("tiny.toml", CALIBRATION);
        let one = program.succeed(&["calibrate", "tiny.toml", "--jobs", "1"]).stdout;
        let many = program.succeed(&["calibrate", "tiny.toml", "--jobs", "4"]).stdout;
        assert_eq!(one, many, "workers changed a calibration");
        let row = |name: &str| -> Vec<String> {
            let line = one.lines().find(|line| line.split_whitespace().next() == Some(name));
            let line = line.unwrap_or_else(|| panic!("no row for {name}: {one}"));
            line.split_whitespace().map(str::to_owned).collect()
        };
        // Settings that move the moments are identified, with the truth inside their 95% set.
        assert!(one.contains("the truth is inside the 95% set"), "{one}");
        for setting in ["lifespan.0", "fertility.1"] {
            let cells = row(setting);
            let parse = |cell: &str| -> u32 {
                cell.parse().unwrap_or_else(|_| panic!("{setting}: {cells:?}"))
            };
            let (lower, upper) = cells[5].trim_end_matches('*').split_once('-').expect("a set");
            let (truth, lower, upper) = (parse(&cells[3]), parse(lower), parse(upper));
            assert_eq!(cells[6], "yes", "{setting} is identified: {one}");
            assert!(lower <= truth && truth <= upper, "{setting} missed: {one}");
        }
        // A setting that does nothing is never called identified.
        let cash = row("cash")[6..].join(" ");
        assert!(
            cash.starts_with("no: its 95% set spans") && cash.ends_with("half its range"),
            "{one}"
        );
        for metric in ["death_rate", "top_tenth_share", "bottom_half_share", "population"] {
            assert_eq!(row(metric).last().map(String::as_str), Some("yes"), "{metric}: {one}");
        }

        // Data from a file. A world cannot come close to a crowded country, and says so.
        let public = CALIBRATION.replace("[truth]", "[ignored]").replace(
            "[ignored]\nseed = 100\nreplications = 16\nvalues = { \"lifespan.0\" = 30, \
             \"fertility.1\" = 30, \"cash\" = 50 }",
            "",
        );
        let public = public
            .replace("name = \"tiny\"", "name = \"public\"\ndata = \"moments.toml\"")
            .replace("metric = \"death_rate\"", "metric = \"death_rate\"\ndata = \"deaths\"")
            .replace("metric = \"top_tenth_share\"", "metric = \"top_tenth_share\"\ndata = \"top\"")
            .replace(
                "metric = \"bottom_half_share\"",
                "metric = \"bottom_half_share\"\ndata = \"bottom\"",
            )
            .replace("metric = \"population\"", "metric = \"population\"\ndata = \"crowd\"");
        write("public.toml", &public);
        let data = "[deaths]\nvalue = 0.03\n[top]\nvalue = 0.3\n[bottom]\nvalue = 0.3\n\
                    [crowd]\nvalue = 100000.0\nsource = \"a census\"\nyear = 2024\n";
        write("moments.toml", data);
        let fitted = program.succeed(&["calibrate", "public.toml"]).stdout;
        let crowd = fitted.lines().find(|line| line.starts_with("population"));
        let crowd: Vec<_> = crowd.expect("a held-out row").split_whitespace().collect();
        assert_eq!((crowd[1], crowd[2], crowd[3], crowd[6]), ("held", "out", "100000.00000", "no"));
        assert!(fitted.contains("truth") && !fitted.contains("objective at the truth"), "{fitted}");
        // A held-out moment takes no part in the search.
        let held = "\n[[moments]]\nmetric = \"population\"\ndata = \"crowd\"\nheld_out = true\n";
        write("without.toml", &public.replace(held, ""));
        let without = program.succeed(&["calibrate", "without.toml"]).stdout;
        let search = |report: &str| report.lines().take(7).collect::<Vec<_>>().join("\n");
        assert_eq!(search(&without), search(&fitted), "a held-out moment moved the search");

        // Refusals name the problem.
        let refusals = [
            (CALIBRATION.replace("seed = 100", "seed = 5"), "overlap"),
            (CALIBRATION.replace("fertility = [10, 30]", ""), "fertility.1: give fertility"),
            (
                CALIBRATION.replace("\"population\"", "\"sugar_price\""),
                "sugar_price has no meaning",
            ),
            (CALIBRATION.replace("\"death_rate\"", "\"elderly_share\""), "never varies"),
            (CALIBRATION.replace("\"cash\" = 50", "\"cash\" = 500"), "outside its range"),
            (CALIBRATION.replace("setting = \"cash\"", "setting = \"cahs\""), "unknown field"),
            (public.replace("data = \"crowd\"", "data = \"census\""), "the data have no census"),
        ];
        for (text, reason) in refusals {
            write("broken.toml", &text);
            let refused = program.run(&["calibrate", "broken.toml"]);
            assert_eq!(refused.code, Some(1), "{reason}: {}", refused.stdout);
            assert!(refused.stderr.contains(reason), "{reason}: {}", refused.stderr);
        }
    }

    fn traces_and_benchmarks_are_structured() {
        let program = Program::new("tracing");
        Self::design(&program, DESIGN);
        let output = program.succeed(&["run", "design.toml"]);
        let lines: Vec<Value> =
            output.stderr.lines().map(|line| serde_json::from_str(line).expect("JSON")).collect();
        let closed: Vec<_> =
            lines.iter().filter(|line| line["fields"]["message"] == "close").collect();
        // The arms of a seed share their work, so the seed is the unit.
        assert_eq!(closed.len(), 5, "one closed root span per seed: {}", output.stderr);
        for line in closed {
            assert_eq!(line["span"]["name"], "run_seed");
            assert!(line["span"]["seed"].is_u64());
            assert!(line["fields"]["time.busy"].is_string());
        }

        let args = ["benchmark", "--agents", "500", "--ticks", "10", "--phases"];
        let timed = program.succeed(&args).stdout;
        let timed: Value = serde_json::from_str(&timed).expect("JSON");
        assert!(timed["agent_steps"].as_u64().is_some_and(|steps| (500..=5_000).contains(&steps)));
        for phase in ["step", "renew", "propose", "claim", "settle", "audit"] {
            assert!(timed["phase_ms"][phase].is_f64(), "{phase}");
        }

        // Enough agents that every kind of shared work is cut into parts.
        let histories = ["1", "3"].map(|threads| {
            let args = ["benchmark", "--full", "--agents", "20000", "--ticks", "8"];
            let timed = program.succeed(&[&args[..], &["--threads", threads]].concat()).stdout;
            let timed: Value = serde_json::from_str(&timed).expect("JSON");
            assert_eq!(timed["threads"].to_string(), threads);
            assert!(timed["fingerprint"].is_string());
            [timed["fingerprint"].clone(), timed["agent_steps"].clone()]
        });
        assert_eq!(histories[0], histories[1], "threads changed a history");

        let table = program.succeed(&["suite", "--largest", "1000", "--runs", "1"]).stdout;
        let rows: Vec<Vec<&str>> = table
            .lines()
            .filter(|line| {
                line.starts_with("| ")
                    && !line.starts_with("| Workload")
                    && !line.starts_with("| ---")
            })
            .map(|line| line.split('|').map(str::trim).collect())
            .collect();
        let workloads: Vec<&str> = rows.iter().map(|row| row[1]).collect();
        assert_eq!(workloads, ["fixed", "starving", "renewing", "full", "segregation"], "{table}");
        let [founders, survivors, alive] = [2, 4, 5].map(|column| rows[0][column]);
        assert!(founders == "1000" && survivors == "1000" && alive == "1000", "{table}");
        let [founders, survivors] = [2, 4].map(|column| rows[2][column].parse::<u32>());
        assert!(
            survivors.expect("a count") > founders.expect("a count"),
            "nobody was born: {table}"
        );
    }
}
