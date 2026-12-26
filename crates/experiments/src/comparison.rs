use std::fmt;

use sugarscape_metrics::{Metrics, Paired};

use crate::{Error, Manifest};

/// An outcome, and whether a final state has it.
type Outcome = (&'static str, fn(&Metrics) -> f64, fn(&Metrics) -> bool);

const OUTCOMES: [Outcome; 16] = [
    ("population", |row| row.population.into(), |_| true),
    ("gini", |row| row.gini, |row| row.population > 0),
    ("theil", |row| row.theil, |row| row.population > 0),
    ("mean_wealth", |row| row.mean_wealth, |row| row.population > 0),
    ("median_wealth", |row| row.median_wealth, |row| row.population > 0),
    ("bottom_half", |row| row.bottom_half_share, |row| row.population > 0),
    ("poverty_rate", |row| row.poverty_rate, |row| row.population > 0),
    ("welfare", |row| row.welfare, |row| row.population > 0),
    ("harvest", |row| row.harvest(), |_| true),
    ("mean_cash", |row| row.mean_cash, |row| row.mean_cash > 0.0),
    ("cash_gini", |row| row.cash_gini, |row| row.mean_cash > 0.0),
    ("persistence", |row| row.persistence, |row| row.descendants > 1),
    ("employment", |row| row.employment_rate, |row| row.capital > 0),
    ("mean_wage", |row| row.mean_wage, |row| row.flows.employed > 0),
    ("capital", |row| row.mean_capital, |row| row.capital > 0),
    ("tax_rate", |row| row.income_tax_rate, |row| row.income_tax_rate > 0.0),
];

struct Line {
    outcome: &'static str,
    control: f64,
    treated: f64,
    difference: Paired,
    /// Holm's adjustment of the p-value over every test reported together.
    adjusted: f64,
}

/// Final-tick outcomes of two arms, matched by seed.
pub(crate) struct Comparison {
    title: String,
    seeds: usize,
    extinct: [usize; 2],
    lines: Vec<Line>,
    /// Tests in the family that `adjusted` accounts for.
    family: usize,
}

impl Comparison {
    /// Adjust every p-value for all the tests of these comparisons, which a reader sees at once.
    pub(crate) fn adjust(comparisons: &mut [Self]) {
        let lines = || comparisons.iter().flat_map(|comparison| &comparison.lines);
        let p: Vec<f64> = lines().map(|line| line.difference.p).collect();
        let mut adjusted = Paired::holm(&p).into_iter();
        for comparison in comparisons.iter_mut() {
            comparison.family = p.len();
            for line in &mut comparison.lines {
                line.adjusted = adjusted.next().expect("one adjusted value per test");
            }
        }
    }

    pub(crate) fn between(control: &Manifest, treated: &Manifest) -> Result<Self, Error> {
        if control.ticks != treated.ticks {
            return Err("the arms ran for different numbers of ticks".into());
        }
        let seeds =
            |manifest: &Manifest| manifest.runs.iter().map(|run| run.seed).collect::<Vec<_>>();
        if seeds(control) != seeds(treated) {
            return Err("the arms ran on different seeds, so no pairs exist".into());
        }
        let pairs: Vec<_> =
            control.runs.iter().zip(&treated.runs).map(|(a, b)| (&a.last, &b.last)).collect();
        let mut lines = Vec::with_capacity(OUTCOMES.len());
        for (outcome, read, exists) in OUTCOMES {
            let values: Vec<_> = pairs
                .iter()
                .filter(|(a, b)| exists(a) && exists(b))
                .map(|(a, b)| (read(a), read(b)))
                .collect();
            let differences: Vec<f64> = values.iter().map(|(a, b)| b - a).collect();
            if let Some(difference) = Paired::estimate(&differences) {
                let mean = |sum: f64| sum / f64::from(difference.pairs);
                lines.push(Line {
                    outcome,
                    control: mean(values.iter().map(|(a, _)| a).sum()),
                    treated: mean(values.iter().map(|(_, b)| b).sum()),
                    difference,
                    adjusted: difference.p,
                });
            }
        }
        let extinct = [control, treated]
            .map(|arm| arm.runs.iter().filter(|run| run.last.population == 0).count());
        let title = format!("{} against {}", treated.arm, control.arm);
        let family = lines.len();
        Ok(Self { title, seeds: pairs.len(), extinct, lines, family })
    }
}

impl fmt::Display for Comparison {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [control, treated] = self.extinct;
        writeln!(
            f,
            "{}: {} paired seeds, extinct {treated} and {control}",
            self.title, self.seeds
        )?;
        writeln!(
            f,
            "  {:<14}{:>12}{:>12}{:>13}{:>12}{:>7}{:>9}{:>9}",
            "outcome", "control", "treated", "difference", "95% margin", "pairs", "p", "holm"
        )?;
        for line in &self.lines {
            let Paired { pairs, mean, margin, p } = line.difference;
            writeln!(
                f,
                "  {:<14}{:>12.4}{:>12.4}{mean:>+13.4}{margin:>12.4}{pairs:>7}{p:>9.4}{:>9.4}",
                line.outcome, line.control, line.treated, line.adjusted
            )?;
        }
        writeln!(
            f,
            "  p tests a zero difference over seeds; holm adjusts it for all {} tests shown",
            self.family
        )
    }
}
