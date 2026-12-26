use std::f64::consts::PI;

use serde_json::json;
use sugarscape_metrics::{Interval, Latin, Morris, Point, Sobol};

use crate::{Case, Random};

/// Designs and estimators of sensitivity against functions whose answers are known.
#[derive(Debug)]
pub struct Sensitivity;

impl Sensitivity {
    /// Bootstrap resamples, enough for a standard error.
    const RESAMPLES: u32 = 200;
    /// Bootstrap standard errors an estimate may stray from the truth.
    const ERRORS: f64 = 6.0;

    /// One of the three methods, in one case of eight.
    pub fn run(case: &mut Case, random: &mut Random) {
        match random.below(24) {
            0 => Self::latin(case, random),
            1 => Self::morris(case, random),
            2 => Self::sobol(case, random),
            _ => {}
        }
    }

    /// Every stratum of every factor holds one point, so the mean of a linear function misses by
    /// at most half a stratum per unit of slope.
    fn latin(case: &mut Case, random: &mut Random) {
        let latin = Latin { factors: random.within(1, 8), points: random.within(1, 300) };
        let slopes: Vec<f64> =
            (0..latin.factors).map(|_| Self::real(random, -10.0, 10.0)).collect();
        case.input = json!({ "target": "latin", "design": format!("{latin:?}"), "slopes": slopes });
        let seed = case.config.seed;
        let points = latin.sample(seed).expect("a design within the limits");
        assert_eq!(points, latin.sample(seed).expect("the same design"), "a design is not keyed");
        let strata = f64::from(latin.points);
        for factor in 0..latin.factors as usize {
            let mut held = vec![0; latin.points as usize];
            for point in &points {
                let value = point[factor];
                assert!((0.0..1.0).contains(&value), "a point outside the cube: {value}");
                held[Self::floor(value * strata, latin.points)] += 1;
            }
            assert!(held.iter().all(|&count| count == 1), "a stratum holds {held:?}");
        }
        let linear = |point: &Point| point.iter().zip(&slopes).map(|(x, c)| x * c).sum::<f64>();
        let estimate = points.iter().map(linear).sum::<f64>() / strata;
        let truth = slopes.iter().sum::<f64>() / 2.0;
        let bound = slopes.iter().map(|c| c.abs()).sum::<f64>() / (2.0 * strata);
        assert!((estimate - truth).abs() <= bound * (1.0 + 1e-9), "{estimate} misses {truth}");
    }

    /// Additive factors have exactly their slope as every effect; a product term spreads its
    /// factors' effects between the slope and the slope plus the product's coefficient.
    fn morris(case: &mut Case, random: &mut Random) {
        let factors = random.within(1, 6);
        let morris =
            Morris { factors, trajectories: random.within(2, 12), levels: 2 * random.within(1, 4) };
        let slopes: Vec<f64> = (0..factors)
            .map(|_| if random.below(4) == 0 { 0.0 } else { Self::real(random, -5.0, 5.0) })
            .collect();
        let pair = (factors >= 2 && random.below(2) == 0)
            .then(|| (random.below(factors) as usize, Self::real(random, -5.0, 5.0)));
        let pair = pair.map(|(first, product)| (first, (first + 1) % factors as usize, product));
        case.input = json!({
            "target": "morris", "design": format!("{morris:?}"), "slopes": slopes,
            "pair": format!("{pair:?}"),
        });
        let model = |x: &Point| {
            let linear = x.iter().zip(&slopes).map(|(x, c)| x * c).sum::<f64>();
            linear + pair.map_or(0.0, |(i, j, product)| product * x[i] * x[j])
        };
        let points = morris.sample(case.config.seed).expect("a design within the limits");
        let (step, levels) = (morris.step(), f64::from(morris.levels - 1));
        for trajectory in points.chunks_exact(factors as usize + 1) {
            for point in trajectory {
                let on_grid = point.iter().all(|&x| {
                    (0.0..=1.0).contains(&x) && ((x * levels).round() - x * levels).abs() < 1e-9
                });
                assert!(on_grid, "a point off the grid: {point:?}");
            }
            let mut moved = vec![0; factors as usize];
            for pair in trajectory.windows(2) {
                for (factor, (a, b)) in pair[0].iter().zip(&pair[1]).enumerate() {
                    if (a - b).abs() > 0.0 {
                        assert!(((a - b).abs() - step).abs() < 1e-12, "a step of {}", a - b);
                        moved[factor] += 1;
                    }
                }
            }
            assert!(moved.iter().all(|&moves| moves == 1), "moves per factor: {moved:?}");
        }
        let outputs: Vec<f64> = points.iter().map(model).collect();
        let screening = morris.analyze(&points, &outputs).expect("a complete design");
        let close = |a: f64, b: f64| (a - b).abs() <= 1e-9 * (1.0 + a.abs() + b.abs());
        for (factor, (found, &slope)) in screening.iter().zip(&slopes).enumerate() {
            match pair {
                Some((i, j, product)) if factor == i || factor == j => {
                    let (low, high) = (slope.min(slope + product), slope.max(slope + product));
                    let inside = (low - 1e-9..=high + 1e-9).contains(&found.mean);
                    assert!(inside, "factor {factor}: mean {} outside the product", found.mean);
                }
                _ => {
                    assert!(close(found.mean, slope), "factor {factor}: mean {found:?}");
                    assert!(close(found.absolute, slope.abs()), "factor {factor}: {found:?}");
                    assert!(found.deviation <= 1e-9 * (1.0 + slope.abs()), "factor {factor}");
                }
            }
        }
        let mut broken = points.clone();
        let first = broken[0].clone();
        broken[1] = first;
        assert!(morris.analyze(&broken, &outputs).is_err(), "a step that moves nothing passed");
    }

    /// Ishigami's function and Sobol's g-function, with indices from their formulas.
    fn sobol(case: &mut Case, random: &mut Random) {
        let samples = 1 << random.within(9, 12);
        let seed = case.config.seed;
        if random.below(2) == 0 {
            let (a, b) = (Self::real(random, 1.0, 10.0), Self::real(random, 0.0, 0.2));
            case.input = json!({ "target": "ishigami", "a": a, "b": b, "samples": samples });
            let model = |x: &Point| {
                let [x1, x2, x3] = [0, 1, 2].map(|i| PI * (2.0 * x[i] - 1.0));
                x1.sin() + a * x2.sin().powi(2) + b * x3.powi(4) * x1.sin()
            };
            let pi4 = PI.powi(4);
            let v1 = 0.5 * (1.0 + b * pi4 / 5.0).powi(2);
            let v2 = a * a / 8.0;
            let v13 = b * b * PI.powi(8) * (1.0 / 18.0 - 1.0 / 50.0);
            let variance = v1 + v2 + v13;
            let truth = [
                [v1 / variance, (v1 + v13) / variance],
                [v2 / variance, v2 / variance],
                [0.0, v13 / variance],
            ];
            Self::check(Sobol { factors: 3, samples }, model, &truth, seed);
        } else {
            let weights: Vec<f64> = (0..random.within(2, 6))
                .map(|_| [0.0, 1.0, 4.5, 9.0, 99.0][random.below(5) as usize])
                .collect();
            case.input = json!({ "target": "g", "a": weights, "samples": samples });
            let model = |x: &Point| {
                let terms = x.iter().zip(&weights);
                terms.map(|(x, a)| ((4.0 * x - 2.0).abs() + a) / (1.0 + a)).product::<f64>()
            };
            let parts: Vec<f64> = weights.iter().map(|a| 1.0 / (3.0 * (1.0 + a).powi(2))).collect();
            let variance = parts.iter().map(|v| 1.0 + v).product::<f64>() - 1.0;
            let truth: Vec<[f64; 2]> = parts
                .iter()
                .map(|v| [v / variance, v * (variance + 1.0) / (1.0 + v) / variance])
                .collect();
            let factors = u32::try_from(weights.len()).expect("few factors");
            Self::check(Sobol { factors, samples }, model, &truth, seed);
        }
    }

    fn check(sobol: Sobol, model: impl Fn(&Point) -> f64, truth: &[[f64; 2]], seed: u64) {
        let points = sobol.sample(seed).expect("a design within the limits");
        let outputs: Vec<f64> = points.iter().map(model).collect();
        let found = sobol.analyze(&outputs, Self::RESAMPLES, seed).expect("finite outputs");
        let near = |interval: &Interval, truth: f64| {
            // A 95% interval spans about four standard errors.
            let error = (interval.high - interval.low) / 3.92;
            (interval.estimate - truth).abs() <= Self::ERRORS * error + 1e-3
        };
        for (factor, (indices, [first, total])) in found.iter().zip(truth).enumerate() {
            assert!(near(&indices.first, *first), "factor {factor}: S = {first}, {indices:?}");
            assert!(near(&indices.total, *total), "factor {factor}: ST = {total}, {indices:?}");
        }
        let mut broken = outputs.clone();
        broken[0] = f64::NAN;
        assert!(sobol.analyze(&broken, 1, seed).is_err(), "an output that is not a number passed");
        assert!(sobol.analyze(&vec![1.0; outputs.len()], 1, seed).is_err(), "no variance passed");
    }

    fn real(random: &mut Random, low: f64, high: f64) -> f64 {
        low + (high - low) * f64::from(random.below(1 << 20)) / f64::from(1 << 20)
    }

    /// The stratum of a value below the number of strata.
    fn floor(value: f64, strata: u32) -> usize {
        (0..strata).take_while(|&stratum| f64::from(stratum + 1) <= value).count()
    }
}
