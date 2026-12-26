/// Mean difference across independent matched pairs, with its uncertainty.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paired {
    /// Number of pairs.
    pub pairs: u32,
    /// Mean of the differences.
    pub mean: f64,
    /// Half the width of the two-sided 95% Student t interval.
    pub margin: f64,
    /// Two-sided p-value of Student's t test that the mean difference is zero, unadjusted.
    pub p: f64,
}

impl Paired {
    /// 97.5% Student t quantiles for 1 to 30 degrees of freedom.
    const QUANTILES: [f64; 30] = [
        12.706, 4.303, 3.182, 2.776, 2.571, 2.447, 2.365, 2.306, 2.262, 2.228, 2.201, 2.179, 2.160,
        2.145, 2.131, 2.120, 2.110, 2.101, 2.093, 2.086, 2.080, 2.074, 2.069, 2.064, 2.060, 2.056,
        2.052, 2.048, 2.045, 2.042,
    ];

    /// Estimate from one difference per pair. Fewer than two pairs carry no uncertainty estimate.
    #[must_use]
    pub fn estimate(differences: &[f64]) -> Option<Self> {
        let pairs = u32::try_from(differences.len()).ok().filter(|&pairs| pairs >= 2)?;
        let count = f64::from(pairs);
        let mean = differences.iter().sum::<f64>() / count;
        let squares: f64 = differences.iter().map(|d| (d - mean).powi(2)).sum();
        let error = (squares / (count - 1.0) / count).sqrt();
        let freedom = count - 1.0;
        let p = match (error > 0.0, mean == 0.0) {
            (true, _) => {
                let t = mean / error;
                Self::incomplete_beta(freedom / 2.0, 0.5, freedom / (freedom + t * t))
            }
            // Equal differences leave no doubt about their mean.
            (false, true) => 1.0,
            (false, false) => 0.0,
        };
        Some(Self { pairs, mean, margin: Self::quantile(pairs - 1) * error, p })
    }

    /// Holm's step-down adjustment (1979) of p-values from one family of tests: the chance of any
    /// false rejection among them stays at most the level that each adjusted value is compared to.
    /// Gives them in the same order.
    #[must_use]
    pub fn holm(p: &[f64]) -> Vec<f64> {
        let mut order: Vec<usize> = (0..p.len()).collect();
        order.sort_by(|&a, &b| p[a].total_cmp(&p[b]));
        let mut adjusted = vec![0.0; p.len()];
        let mut highest: f64 = 0.0;
        for (rank, &test) in (0_u32..).zip(&order) {
            let remaining = f64::from(u32::try_from(p.len()).expect("few tests") - rank);
            highest = highest.max((remaining * p[test]).min(1.0));
            adjusted[test] = highest;
        }
        adjusted
    }

    /// The regularized incomplete beta function `I_x(a, b)`, by the continued fraction of
    /// Numerical Recipes (Press and others, 2007, section 6.4). For Student's t with `n` degrees
    /// of freedom, `I_{n/(n+t^2)}(n/2, 1/2)` is the two-sided tail.
    fn incomplete_beta(a: f64, b: f64, x: f64) -> f64 {
        if x <= 0.0 {
            return 0.0;
        }
        if x >= 1.0 {
            return 1.0;
        }
        let front = (Self::ln_gamma(a + b) - Self::ln_gamma(a) - Self::ln_gamma(b)
            + a * x.ln()
            + b * (1.0 - x).ln())
        .exp();
        // The fraction converges fast on this side of the mean, and symmetry gives the other.
        if x < (a + 1.0) / (a + b + 2.0) {
            front * Self::fraction(a, b, x) / a
        } else {
            1.0 - front * Self::fraction(b, a, 1.0 - x) / b
        }
    }

    /// Lentz's evaluation of the continued fraction for the incomplete beta function, in the
    /// names of Numerical Recipes: `numerator` and `denominator` are its `c` and `d`.
    fn fraction(a: f64, b: f64, x: f64) -> f64 {
        const TINY: f64 = 1e-300;
        let away = |value: f64| if value.abs() < TINY { TINY } else { value };
        let mut numerator = 1.0;
        let mut denominator = 1.0 / away(1.0 - (a + b) * x / (a + 1.0));
        let mut value = denominator;
        for step in 1..=300 {
            let step = f64::from(step);
            let even = step * (b - step) * x / ((a + 2.0 * step - 1.0) * (a + 2.0 * step));
            let odd =
                -(a + step) * (a + b + step) * x / ((a + 2.0 * step) * (a + 2.0 * step + 1.0));
            for term in [even, odd] {
                denominator = 1.0 / away(1.0 + term * denominator);
                numerator = away(1.0 + term / numerator);
                value *= denominator * numerator;
            }
            if (denominator * numerator - 1.0).abs() < 1e-15 {
                break;
            }
        }
        value
    }

    /// The logarithm of the gamma function for positive arguments, by Lanczos's approximation
    /// with the coefficients of Numerical Recipes, accurate to about 1e-15.
    fn ln_gamma(x: f64) -> f64 {
        const COEFFICIENTS: [f64; 14] = [
            57.156_235_665_862_92,
            -59.597_960_355_475_49,
            14.136_097_974_741_746,
            -0.491_913_816_097_620_2,
            0.339_946_499_848_118_9e-4,
            0.465_236_289_270_485_7e-4,
            -0.983_744_753_048_795_3e-4,
            0.158_088_703_224_912_5e-3,
            -0.210_264_441_724_104_9e-3,
            0.217_439_618_115_212_6e-3,
            -0.164_318_106_536_763_9e-3,
            0.844_182_239_838_527_4e-4,
            -0.261_908_384_015_814_1e-4,
            0.368_991_826_595_316_2e-5,
        ];
        let shifted = x + 5.242_187_5;
        let head = (x + 0.5) * shifted.ln() - shifted;
        let mut denominator = x;
        let mut series = 0.999_999_999_999_997_1;
        for coefficient in COEFFICIENTS {
            denominator += 1.0;
            series += coefficient / denominator;
        }
        head + (2.506_628_274_631_000_5 * series / x).ln()
    }

    fn quantile(freedom: u32) -> f64 {
        let tabulated = Self::QUANTILES.get(freedom as usize - 1);
        // First two terms of the Cornish-Fisher expansion around the normal quantile.
        let (z, d) = (1.959_964_f64, f64::from(freedom));
        let expanded = z
            + (z.powi(3) + z) / (4.0 * d)
            + (5.0 * z.powi(5) + 16.0 * z.powi(3) + 3.0 * z) / (96.0 * d * d);
        tabulated.copied().unwrap_or(expanded)
    }
}
