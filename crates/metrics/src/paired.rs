/// Mean difference across independent matched pairs, with its uncertainty.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paired {
    /// Number of pairs.
    pub pairs: u32,
    /// Mean of the differences.
    pub mean: f64,
    /// Half the width of the two-sided 95% Student t interval.
    pub margin: f64,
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
        Some(Self { pairs, mean, margin: Self::quantile(pairs - 1) * error })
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
