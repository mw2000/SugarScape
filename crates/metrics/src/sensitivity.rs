use sugarscape_engine::{Draws, Purpose};

/// A point in the unit cube, one coordinate per factor. Zero is the bottom of a factor's range and
/// one its top.
pub type Point = Vec<f64>;

/// Most factors a design varies.
pub const FACTORS_MAX: u32 = 64;
/// Most points a design has, which is the number of times a model runs.
pub const POINTS_MAX: u32 = 1 << 20;

/// Uniform in `[0, 1)` from the 52 high bits of a draw, without a cast that rounds.
fn unit(value: u64) -> f64 {
    f64::from_bits(0x3ff0_0000_0000_0000 | value >> 12) - 1.0
}

/// Uniform in `0..limit`, with bias below `limit / 2^64`.
fn below(value: u64, limit: u32) -> u32 {
    let scaled = u128::from(value) * u128::from(limit);
    u32::try_from(scaled >> 64).expect("a scaled draw is below its limit")
}

fn count(values: usize) -> f64 {
    f64::from(u32::try_from(values).expect("designs are limited to POINTS_MAX"))
}

fn mean(values: impl ExactSizeIterator<Item = f64>) -> f64 {
    let length = count(values.len());
    values.sum::<f64>() / length
}

/// Refuse what no estimate can use.
fn check_outputs(outputs: &[f64], expected: usize) -> Result<(), String> {
    if outputs.len() != expected {
        return Err(format!("expected {expected} outputs, one per point, got {}", outputs.len()));
    }
    match outputs.iter().position(|output| !output.is_finite()) {
        Some(point) => Err(format!("the output of point {point} is not a finite number")),
        None => Ok(()),
    }
}

/// A Latin hypercube: each factor's range is cut into as many
/// equal strata as there are points, and every stratum holds exactly one point. Strata are paired
/// across factors at random, and each point lies uniformly within its stratum.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Latin {
    /// Number of factors.
    pub factors: u32,
    /// Number of points.
    pub points: u32,
}

impl Latin {
    /// The points, keyed by the seed under `Purpose::Design`.
    ///
    /// # Errors
    ///
    /// Refuses no factors, no points, or more than the limits.
    pub fn sample(&self, seed: u64) -> Result<Vec<Point>, String> {
        let checks = [
            ((1..=FACTORS_MAX).contains(&self.factors), "factors out of range"),
            ((1..=POINTS_MAX).contains(&self.points), "points out of range"),
        ];
        if let Some((_, broken)) = checks.iter().find(|(holds, _)| !holds) {
            return Err((*broken).into());
        }
        let draws = Draws(seed);
        let mut points = vec![vec![0.0; self.factors as usize]; self.points as usize];
        let mut strata: Vec<u32> = (0..self.points).collect();
        for factor in 0..self.factors {
            // A Fisher-Yates shuffle, then a place within each stratum.
            for last in (1..self.points).rev() {
                let other = below(draws.value(Purpose::Design, 2 * factor, last), last + 1);
                strata.swap(last as usize, other as usize);
            }
            for (point, (row, &stratum)) in (0..).zip(points.iter_mut().zip(&strata)) {
                let within = unit(draws.value(Purpose::Design, 2 * factor + 1, point));
                row[factor as usize] = (f64::from(stratum) + within) / f64::from(self.points);
            }
        }
        Ok(points)
    }
}

/// Elementary effects of one factor, on the scale of its whole range.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screening {
    /// Mean effect. Effects of opposite sign cancel in it.
    pub mean: f64,
    /// Mean absolute effect, `mu*` of Campolongo, Cariboni and Saltelli (2007).
    pub absolute: f64,
    /// Standard deviation of the effects: zero when the factor acts alone and linearly.
    pub deviation: f64,
}

/// Morris screening (1991): trajectories through a grid of levels that move one factor at a time
/// by the same step, so every move measures one elementary effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Morris {
    /// Number of factors.
    pub factors: u32,
    /// Number of trajectories, each of `factors + 1` points.
    pub trajectories: u32,
    /// Levels of the grid on each factor, an even number. The step is `levels / (2 (levels - 1))`.
    pub levels: u32,
}

impl Morris {
    /// Most levels.
    pub const LEVELS_MAX: u32 = 64;

    fn check(&self) -> Result<(), String> {
        let points = u64::from(self.trajectories) * (u64::from(self.factors) + 1);
        let checks = [
            ((1..=FACTORS_MAX).contains(&self.factors), "factors out of range"),
            (self.trajectories >= 2, "Morris screening needs at least two trajectories"),
            (points <= POINTS_MAX.into(), "too many points"),
            (
                (2..=Self::LEVELS_MAX).contains(&self.levels) && self.levels.is_multiple_of(2),
                "levels must be even, from 2 to 64",
            ),
        ];
        match checks.iter().find(|(holds, _)| !holds) {
            Some((_, broken)) => Err((*broken).into()),
            None => Ok(()),
        }
    }

    /// Distance between the two points of an elementary effect.
    #[must_use]
    pub fn step(&self) -> f64 {
        f64::from(self.levels) / (2.0 * f64::from(self.levels - 1))
    }

    /// The points, trajectory by trajectory, keyed by the seed under `Purpose::Design`.
    ///
    /// # Errors
    ///
    /// Refuses designs outside the limits.
    pub fn sample(&self, seed: u64) -> Result<Vec<Point>, String> {
        self.check()?;
        let draws = Draws(seed);
        let (step, half) = (self.step(), self.levels / 2);
        let mut points = Vec::with_capacity((self.trajectories * (self.factors + 1)) as usize);
        for trajectory in 0..self.trajectories {
            let draw = |entity: u32| draws.value(Purpose::Design, trajectory, entity);
            let factors = self.factors;
            // A base level low enough to step up from, and a direction for every factor.
            let mut point: Point = (0..factors)
                .map(|factor| {
                    let level = f64::from(below(draw(factor), half));
                    let falls = below(draw(factors + factor), 2) == 1;
                    level / f64::from(self.levels - 1) + if falls { step } else { 0.0 }
                })
                .collect();
            let mut order: Vec<u32> = (0..factors).collect();
            for last in (1..factors).rev() {
                order.swap(last as usize, below(draw(2 * factors + last), last + 1) as usize);
            }
            points.push(point.clone());
            for factor in order {
                let coordinate = &mut point[factor as usize];
                *coordinate =
                    if *coordinate >= step { *coordinate - step } else { *coordinate + step };
                points.push(point.clone());
            }
        }
        Ok(points)
    }

    /// Screen every factor from the outputs at the points that were actually run. Points may
    /// differ from the design, as when a setting takes whole numbers; each effect divides by the
    /// move that was made.
    ///
    /// # Errors
    ///
    /// Refuses outputs that are missing or not finite, and points that are not trajectories that
    /// move every factor once.
    pub fn analyze(&self, points: &[Point], outputs: &[f64]) -> Result<Vec<Screening>, String> {
        self.check()?;
        let length = (self.trajectories * (self.factors + 1)) as usize;
        check_outputs(outputs, length)?;
        if points.len() != length || points.iter().any(|point| point.len() != self.factors as usize)
        {
            return Err("the points are not those of this design".into());
        }
        let mut effects =
            vec![Vec::with_capacity(self.trajectories as usize); self.factors as usize];
        for (trajectory, (points, outputs)) in points
            .chunks_exact(self.factors as usize + 1)
            .zip(outputs.chunks_exact(self.factors as usize + 1))
            .enumerate()
        {
            for (pair, values) in points.windows(2).zip(outputs.windows(2)) {
                let moved: Vec<usize> = (0..pair[0].len())
                    .filter(|&factor| (pair[0][factor] - pair[1][factor]).abs() > 0.0)
                    .collect();
                let &[factor] = moved.as_slice() else {
                    return Err(format!(
                        "trajectory {trajectory} moves {} factors at once; widen the range of a \
                         factor that takes whole numbers, or use fewer levels",
                        moved.len()
                    ));
                };
                let effect = (values[1] - values[0]) / (pair[1][factor] - pair[0][factor]);
                effects[factor].push(effect);
            }
        }
        effects
            .iter()
            .enumerate()
            .map(|(factor, effects)| {
                if effects.len() != self.trajectories as usize {
                    return Err(format!("factor {factor} does not move once in every trajectory"));
                }
                let average = mean(effects.iter().copied());
                let squares = effects.iter().map(|effect| (effect - average).powi(2)).sum::<f64>();
                Ok(Screening {
                    mean: average,
                    absolute: mean(effects.iter().map(|effect| effect.abs())),
                    deviation: (squares / (count(effects.len()) - 1.0)).sqrt(),
                })
            })
            .collect()
    }
}

/// An estimate with a 95% percentile bootstrap interval.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Interval {
    /// Estimate from all samples.
    pub estimate: f64,
    /// 2.5th percentile over resamples.
    pub low: f64,
    /// 97.5th percentile over resamples.
    pub high: f64,
}

/// Shares of the output's variance that one factor explains.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Indices {
    /// What the factor explains alone.
    pub first: Interval,
    /// What it explains alone and with all others: one minus what remains once it is known.
    pub total: Interval,
}

/// Variance-based sensitivity (Sobol, 1993) with the estimators of Saltelli and others (2010):
/// Saltelli's for first-order indices and Jansen's for total indices. Two independent samples `A`
/// and `B` of uniform points are drawn; for each factor `i`, `AB_i` is `A` with column `i` from
/// `B`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sobol {
    /// Number of factors.
    pub factors: u32,
    /// Rows of `A` and of `B`. The model runs `samples * (factors + 2)` times.
    pub samples: u32,
}

impl Sobol {
    /// Most bootstrap resamples.
    pub const RESAMPLES_MAX: u32 = 10_000;

    fn check(self) -> Result<(), String> {
        let points = u64::from(self.samples) * (u64::from(self.factors) + 2);
        let checks = [
            ((1..=FACTORS_MAX).contains(&self.factors), "factors out of range"),
            (self.samples >= 2, "Sobol indices need at least two samples"),
            (points <= POINTS_MAX.into(), "too many points"),
        ];
        match checks.iter().find(|(holds, _)| !holds) {
            Some((_, broken)) => Err((*broken).into()),
            None => Ok(()),
        }
    }

    /// The points: all of `A`, all of `B`, then each `AB_i` in the order of the factors. Keyed by
    /// the seed under `Purpose::Design`.
    ///
    /// # Errors
    ///
    /// Refuses designs outside the limits.
    pub fn sample(&self, seed: u64) -> Result<Vec<Point>, String> {
        self.check()?;
        let draws = Draws(seed);
        let matrix = |offset: u32| -> Vec<Point> {
            (0..self.samples)
                .map(|row| {
                    let factors = 0..self.factors;
                    factors
                        .map(|factor| unit(draws.value(Purpose::Design, offset + factor, row)))
                        .collect()
                })
                .collect()
        };
        let (a, b) = (matrix(0), matrix(FACTORS_MAX));
        let mut points = Vec::with_capacity((self.samples * (self.factors + 2)) as usize);
        points.extend_from_slice(&a);
        points.extend_from_slice(&b);
        for factor in 0..self.factors as usize {
            points.extend(a.iter().zip(&b).map(|(a, b)| {
                let mut mixed = a.clone();
                mixed[factor] = b[factor];
                mixed
            }));
        }
        Ok(points)
    }

    /// Estimate every factor's indices from the outputs in the order of `sample`, with intervals
    /// from resampling rows under `Purpose::Bootstrap`.
    ///
    /// # Errors
    ///
    /// Refuses outputs that are missing, not finite, or all equal, and resamples out of range.
    pub fn analyze(
        &self,
        outputs: &[f64],
        resamples: u32,
        seed: u64,
    ) -> Result<Vec<Indices>, String> {
        self.check()?;
        let (rows, factors) = (self.samples as usize, self.factors as usize);
        check_outputs(outputs, rows * (factors + 2))?;
        if !(1..=Self::RESAMPLES_MAX).contains(&resamples) {
            return Err("resamples out of range".into());
        }
        // Shares of variance do not depend on the mean, but the first-order estimator's error grows
        // with it, so every output is measured from the mean of `A` and `B`.
        let center = mean(outputs[..2 * rows].iter().copied());
        let centered: Vec<f64> = outputs.iter().map(|output| output - center).collect();
        let block = |index: usize| &centered[index * rows..(index + 1) * rows];
        let (a, b) = (block(0), block(1));
        let all: Vec<usize> = (0..rows).collect();
        let draws = Draws(seed);
        let samples: Vec<Vec<usize>> = (0..resamples)
            .map(|resample| {
                let row = |entity| draws.value(Purpose::Bootstrap, resample, entity);
                (0..self.samples).map(|entity| below(row(entity), self.samples) as usize).collect()
            })
            .collect();
        // Over both samples, which are independent draws of the same distribution.
        let variance = |rows: &[usize]| {
            let values = count(2 * rows.len());
            let average = rows.iter().map(|&row| a[row] + b[row]).sum::<f64>() / values;
            let squares =
                rows.iter().map(|&row| (a[row] - average).powi(2) + (b[row] - average).powi(2));
            squares.sum::<f64>() / values
        };
        let variances: Vec<f64> = samples.iter().map(|rows| variance(rows)).collect();
        let whole = variance(&all);
        if whole == 0.0 {
            return Err("the output does not vary, so no share of its variance exists".into());
        }
        (0..factors)
            .map(|factor| {
                let mixed = block(factor + 2);
                let indices = |rows: &[usize], total: f64| {
                    let first = mean(rows.iter().map(|&row| b[row] * (mixed[row] - a[row])));
                    let rest = mean(rows.iter().map(|&row| (a[row] - mixed[row]).powi(2)));
                    [first / total, rest / 2.0 / total]
                };
                let [first, total] = indices(&all, whole);
                let (mut firsts, mut totals) = (Vec::new(), Vec::new());
                for (rows, &variance) in samples.iter().zip(&variances) {
                    let [first, total] = indices(rows, variance);
                    firsts.push(first);
                    totals.push(total);
                }
                let interval = |estimate, mut draws: Vec<f64>| {
                    draws.sort_by(f64::total_cmp);
                    Interval {
                        estimate,
                        low: Self::percentile(&draws, 25),
                        high: Self::percentile(&draws, 975),
                    }
                };
                let (first, total) = (interval(first, firsts), interval(total, totals));
                Ok(Indices { first, total })
            })
            .collect()
    }

    /// Linear interpolation between order statistics of sorted values, at `thousandths / 1000`.
    fn percentile(sorted: &[f64], thousandths: u32) -> f64 {
        let last = u32::try_from(sorted.len() - 1).expect("resamples are limited");
        let place = last * thousandths;
        let (index, rest) = ((place / 1000) as usize, place % 1000);
        let (lower, upper) = (sorted[index], sorted[(index + 1).min(sorted.len() - 1)]);
        lower + (upper - lower) * f64::from(rest) / 1000.0
    }
}
