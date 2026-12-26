use std::fmt::Write as _;

use serde::Deserialize;
use sugarscape_classics::{Board, Colony, Exchange, Market, Segregation, Sugarscape};
use sugarscape_metrics::{Metrics, Paired};
use tracing::instrument;

use crate::Error;

/// A study of a published model: versions of it, run on consecutive seeds.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Classic {
    version: u32,
    ticks: u32,
    /// Ticks before the first observation.
    #[serde(default)]
    settle: u32,
    /// Ticks between observations, which are averaged within a world.
    #[serde(default = "Classic::every")]
    every: u32,
    seed: u64,
    replications: u32,
    arms: Vec<Version>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Version {
    name: String,
    #[serde(flatten)]
    model: Model,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Model {
    Exchange(Market),
    Segregation(Board),
    Sugarscape(Colony),
}

impl Model {
    fn outcomes(&self) -> &'static [&'static str] {
        match self {
            Self::Exchange(_) => &["gini", "penniless", "richest"],
            Self::Segregation(_) => &["like", "apart", "moves"],
            Self::Sugarscape(_) => &["people", "gini", "vision", "metabolism"],
        }
    }
}

impl Classic {
    const VERSION: u32 = 1;

    fn every() -> u32 {
        1
    }

    pub(crate) fn parse(text: &str) -> Result<Self, Error> {
        let study: Self = toml::from_str(text)?;
        if study.version != Self::VERSION {
            return Err(format!("unsupported version {}", study.version).into());
        }
        if study.settle >= study.ticks || study.every == 0 {
            return Err("nothing would be observed".into());
        }
        if study.replications == 0 || study.seed.checked_add(study.replications.into()).is_none() {
            return Err("replications out of range".into());
        }
        Ok(study)
    }

    /// Run everything on some threads, and give a table of means over worlds.
    pub(crate) fn report(&self, workers: usize) -> Result<String, Error> {
        let mut text = String::new();
        for arm in &self.arms {
            let worlds = self.worlds(arm, workers)?;
            writeln!(text, "{}: {} worlds", arm.name, worlds.len())?;
            for (index, outcome) in arm.model.outcomes().iter().enumerate() {
                let values: Vec<f64> = worlds.iter().map(|world| world[index]).collect();
                match Paired::estimate(&values) {
                    Some(Paired { mean, margin, .. }) => {
                        writeln!(text, "  {outcome:<12}{mean:>10.4} ± {margin:.4}")?;
                    }
                    None => writeln!(text, "  {outcome:<12}{:>10.4}", values[0])?,
                }
            }
        }
        Ok(text)
    }

    fn worlds(&self, arm: &Version, workers: usize) -> Result<Vec<Vec<f64>>, Error> {
        let mut seeds = Vec::new();
        for offset in 0..u64::from(self.replications) {
            seeds.push(self.seed + offset);
        }
        let part = seeds.len().div_ceil(workers.max(1));
        std::thread::scope(|scope| {
            let parts: Vec<_> = seeds
                .chunks(part)
                .map(|seeds| {
                    let run = || seeds.iter().map(|&seed| self.world(arm, seed)).collect();
                    scope.spawn(run)
                })
                .collect();
            let mut worlds = Vec::with_capacity(seeds.len());
            for part in parts {
                let part: Result<Vec<_>, Error> = part.join().expect("no model panics");
                worlds.extend(part?);
            }
            Ok(worlds)
        })
    }

    /// Mean outcomes of one world over its observations.
    #[instrument(name = "run_classic", parent = None, skip(self, arm), err, fields(arm = %arm.name))]
    fn world(&self, arm: &Version, seed: u64) -> Result<Vec<f64>, Error> {
        let mut sums = vec![0.0; arm.model.outcomes().len()];
        let mut count = 0.0;
        let mut observe = |tick: u32, outcomes: &dyn Fn() -> Vec<f64>| {
            if tick > self.settle && (tick - self.settle).is_multiple_of(self.every) {
                sums.iter_mut().zip(outcomes()).for_each(|(sum, value)| *sum += value);
                count += 1.0;
            }
        };
        match arm.model {
            Model::Exchange(market) => {
                let mut exchange = Exchange::new(market, seed)?;
                for tick in 1..=self.ticks {
                    exchange.step();
                    observe(tick, &|| Self::fortunes(&exchange));
                }
            }
            Model::Segregation(board) => {
                let mut town = Segregation::new(board, seed)?;
                for tick in 1..=self.ticks {
                    let moves = town.step();
                    observe(tick, &|| Self::neighborhoods(&town, moves));
                }
            }
            Model::Sugarscape(colony) => {
                let mut scape = Sugarscape::new(colony, seed)?;
                for tick in 1..=self.ticks {
                    scape.step();
                    observe(tick, &|| Self::society(&scape));
                }
            }
        }
        if count == 0.0 {
            return Err("nothing was observed".into());
        }
        Ok(sums.into_iter().map(|sum| sum / count).collect())
    }

    /// Gini coefficient, share of people without money, and share of all money the richest holds.
    fn fortunes(exchange: &Exchange) -> Vec<f64> {
        let mut money = exchange.money().to_vec();
        money.sort_unstable();
        let penniless =
            Metrics::ratio(money.partition_point(|&m| m == 0) as u64, money.len() as u64);
        let total = money.iter().sum();
        vec![Metrics::gini_of(&money), penniless, Metrics::ratio(money[money.len() - 1], total)]
    }

    /// Share of like neighbors, share of people without unlike ones, and people who moved.
    fn neighborhoods(town: &Segregation, moves: u32) -> Vec<f64> {
        let (mut like, mut all, mut apart, mut people) = (0_u64, 0_u64, 0_u64, 0_u64);
        for [same, other] in town.surroundings() {
            like += u64::from(same);
            all += u64::from(same + other);
            apart += u64::from(other == 0);
            people += 1;
        }
        vec![Metrics::ratio(like, all), Metrics::ratio(apart, people), f64::from(moves)]
    }

    /// The living, the Gini coefficient of their sugar, and their mean vision and metabolism.
    fn society(scape: &Sugarscape) -> Vec<f64> {
        let foragers = scape.foragers();
        let mut sugar: Vec<u64> = foragers.iter().map(|forager| forager.sugar).collect();
        sugar.sort_unstable();
        let people = foragers.len() as u64;
        let vision = foragers.iter().map(|forager| u64::from(forager.vision)).sum();
        let metabolism = foragers.iter().map(|forager| u64::from(forager.metabolism)).sum();
        let mean = |total| Metrics::ratio(total, people);
        vec![Metrics::ratio(people, 1), Metrics::gini_of(&sugar), mean(vision), mean(metabolism)]
    }
}
