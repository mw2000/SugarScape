use std::io::Write as _;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::process::ExitCode;

use serde_json::{Value, json};
use sugarscape_engine::{
    Auction, Config, Credit, Franchise, Government, Industry, Landscape, Market, Ties, Vote,
};

/// Input generator, independent of the engine's randomness.
#[derive(Debug)]
pub struct Random(u64);

impl Random {
    /// Draw from `0..limit`.
    pub fn below(&mut self, limit: u32) -> u32 {
        // xorshift64*, from any nonzero state.
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        let scaled = (self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 32) * u64::from(limit);
        u32::try_from(scaled >> 32).expect("a scaled draw is below its limit")
    }

    /// Draw from an inclusive range.
    pub fn within(&mut self, low: u32, high: u32) -> u32 {
        low + self.below(high - low + 1)
    }
}

/// Reproduction data, updated before each action that could fail.
#[derive(Debug)]
pub struct Case {
    /// Initial world.
    pub config: Config,
    /// Shocks attempted so far.
    pub shocks: Vec<u32>,
    /// Further input, specific to the test.
    pub input: Value,
}

impl Case {
    fn draw(seed: u64, random: &mut Random) -> Self {
        let (width, height) = (random.within(1, 12), random.within(1, 12));
        let cells = width * height;
        let capacity = random.within(1, 12);
        let (vision, metabolism) = (random.within(1, 4), random.within(1, 4));
        let (lifespan, spice) = (random.within(1, 40), random.within(1, 4));
        let has_spice = random.below(3) > 0;
        let age = random.within(1, 12);
        let fertility = (random.below(3) > 0).then(|| [age, age + random.below(30)]);
        // Cheap children let small worlds span many generations.
        let wealth = if random.below(2) == 0 { random.within(1, 4) } else { random.within(1, 30) };
        let cash = if random.below(3) > 0 { random.within(1, 300) } else { 0 };
        let market = (cash > 0 && random.below(5) > 0).then(|| Market {
            rounds: random.within(1, 4),
            auction: [Auction::Uniform, Auction::Discriminatory][random.below(2) as usize],
            thrift: random.within(1, 8),
        });
        let government = (cash > 0 && random.below(4) > 0).then(|| Self::government(random));
        let agents = match random.below(6) {
            0 => 1,
            1 => cells,
            _ => random.within(1, cells),
        };
        let industry = (market.is_some() && random.below(4) > 0)
            .then(|| Self::industry(agents, has_spice, random));
        let credit = (industry.is_some() && random.below(3) > 0).then(|| Self::credit(random));
        let config = Config {
            width,
            height,
            agents,
            capacity,
            regrowth: random.within(1, capacity),
            lifespan: [lifespan, lifespan + random.below(12)],
            wealth,
            vision: [vision, vision + random.below(16)],
            metabolism: [metabolism, metabolism + random.below(5)],
            spice: has_spice.then(|| [spice, spice + random.below(5)]),
            trade: if has_spice { [0, 1, 3, 100][random.below(4) as usize] } else { 0 },
            fertility,
            inheritance: fertility.is_some() && random.below(3) > 0,
            cash,
            market,
            government,
            industry,
            credit,
            torus: random.below(2) == 1,
            landscape: [Landscape::Peaks, Landscape::Scattered][random.below(2) as usize],
            seed,
            mixed_ages: random.below(2) == 1,
            ties: if random.below(3) == 0 { Ties::Index } else { Ties::Random },
        };
        Self { config, shocks: Vec::new(), input: Value::Null }
    }

    /// Draw firms, often poor or fragile ones, and with two goods often firms that need materials.
    fn industry(agents: u32, has_spice: bool, random: &mut Random) -> Industry {
        Industry {
            firms: random.within(1, agents.min(5)),
            cash: random.below(3) * random.below(200),
            // Only cheap firms find founders in poor worlds.
            capital: if random.below(2) == 0 { random.within(1, 4) } else { random.within(1, 200) },
            productivity: random.within(1, 100_000),
            depreciation: match random.below(4) {
                0 => 0,
                1 => Government::WHOLE - 1,
                _ => random.within(1, 3_000),
            },
            automation: match random.below(4) {
                0 | 1 => 0,
                2 => random.within(1, 500),
                _ => random.within(1, Government::WHOLE),
            },
            arrival: random.below(20),
            adjustment: match random.below(4) {
                0 | 1 => 0,
                2 => random.within(1, 2_000),
                _ => random.within(1, Government::WHOLE),
            },
            patience: if random.below(2) == 0 { 0 } else { random.within(1, 15) },
            entrants: random.within(1, 4),
            materials: match random.below(4) {
                0 if has_spice => random.within(1, 3_000),
                1 if has_spice => random.within(1, Government::WHOLE - 1),
                _ => 0,
            },
        }
    }

    /// Draw a bank, often one that cannot survive its loans.
    fn credit(random: &mut Random) -> Credit {
        Credit {
            reserve: random.within(1, 2_000),
            leverage: random.within(1, 8),
            interest: match random.below(4) {
                0 => 0,
                1 => random.within(1, Government::WHOLE),
                _ => random.within(1, 500),
            },
            collateral: match random.below(3) {
                0 => Government::WHOLE,
                _ => random.within(0, Government::WHOLE),
            },
            saving: match random.below(4) {
                0 | 1 => 0,
                2 => Government::WHOLE,
                _ => random.within(1, Government::WHOLE),
            },
            deposit_rate: match random.below(4) {
                0 => 0,
                1 => random.within(1, Government::WHOLE),
                _ => random.within(1, 300),
            },
        }
    }

    /// Draw a policy that a government bound by a constitution can enact.
    pub(crate) fn reform(constitution: &Government, random: &mut Random) -> Government {
        let mut policy = Self::government(random);
        if constitution.vote.is_some() {
            policy.income_tax = vec![[0, random.within(0, Government::WHOLE)]];
        }
        let Government { period, mint, vote, .. } = *constitution;
        Government { period, mint, vote, ..policy }
    }

    /// Draw a policy, often an extreme one.
    pub(crate) fn government(random: &mut Random) -> Government {
        let mut rate = || match random.below(4) {
            0 => 0,
            1 => Government::WHOLE,
            _ => random.within(1, Government::WHOLE),
        };
        let [sales_tax, wealth_tax, estate_tax, low, high] = [(); 5].map(|()| rate());
        let from = random.below(20);
        let brackets = [[from, low], [from + random.within(1, 60), high]];
        let vote = (random.below(3) == 0).then(|| Vote {
            step: random.within(1, 6_000),
            by: [Franchise::Person, Franchise::Cash][random.below(2) as usize],
        });
        let mut income_tax = brackets[..random.below(3) as usize].to_vec();
        if vote.is_some() {
            income_tax = vec![[0, high]; random.below(2) as usize];
        }
        Government {
            period: random.within(1, 7),
            sales_tax,
            income_tax,
            wealth_tax,
            estate_tax,
            transfer: random.within(0, 60),
            below: (random.below(2) == 0).then(|| random.within(1, 200)),
            mint: if random.below(2) == 0 { 0 } else { random.within(1, 500) },
            vote,
        }
    }
}

/// Runs a test over seeds and reports the first failure.
#[derive(Debug)]
pub struct Harness;

impl Harness {
    /// Handle the arguments `SEED COUNT` for the package's binary.
    pub fn launch(package: &str, test: fn(&mut Case, &mut Random)) -> ExitCode {
        let args: Vec<_> = std::env::args().skip(1).map(|arg| arg.parse::<u64>().ok()).collect();
        let [Some(first @ 1..), Some(count @ 1..)] = args[..] else {
            let _ = writeln!(std::io::stderr(), "usage: cargo run -p {package} -- SEED COUNT");
            return ExitCode::from(2);
        };
        for seed in (first..).take(usize::try_from(count).unwrap_or(usize::MAX)) {
            let mut random = Random(seed);
            // Neighboring seeds start out alike; a few draws pull them apart.
            for _ in 0..16 {
                random.below(1);
            }
            let mut case = Case::draw(seed, &mut random);
            let result = catch_unwind(AssertUnwindSafe(|| test(&mut case, &mut random)));
            if result.is_err() {
                Self::report(package, seed, &case);
                return ExitCode::FAILURE;
            }
        }
        let _ = writeln!(std::io::stdout(), "{package}: {count} cases passed from seed {first}");
        ExitCode::SUCCESS
    }

    fn report(package: &str, seed: u64, case: &Case) {
        let text = json!({
            "seed": seed,
            "config": case.config,
            "shocks": case.shocks,
            "input": case.input,
        })
        .to_string();
        let path = PathBuf::from("failures").join(format!("{package}-{seed}.json"));
        let saved = std::fs::create_dir_all("failures").and_then(|()| std::fs::write(&path, &text));
        let mut stderr = std::io::stderr().lock();
        let _ = match saved {
            Ok(()) => writeln!(stderr, "input saved to {}", path.display()),
            Err(error) => writeln!(stderr, "cannot save {}: {error}\n{text}", path.display()),
        };
        let _ = writeln!(stderr, "reproduce: cargo run -p {package} -- {seed} 1");
    }
}
