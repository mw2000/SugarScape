use crate::draws::{Draws, Purpose};
use crate::{Config, Landscape};

/// Derives the fixed parts of a world from its configuration.
pub(crate) struct Terrain;

impl Terrain {
    /// Capacity of every cell, in row-major order.
    pub(crate) fn capacities(config: &Config) -> Vec<u32> {
        let mut capacities: Vec<u32> = (0..config.height)
            .flat_map(|y| (0..config.width).map(move |x| Self::terrace(config, x, y)))
            .collect();
        if config.landscape == Landscape::Scattered {
            let cells = config.cells();
            Self::shuffle(&mut capacities, cells, Purpose::Terrain, Draws(config.seed));
        }
        capacities
    }

    /// Distinct starting cells, one per agent.
    pub(crate) fn placements(config: &Config) -> Vec<u32> {
        let mut cells: Vec<u32> = (0..config.cells()).collect();
        Self::shuffle(&mut cells, config.agents, Purpose::Placement, Draws(config.seed));
        cells.truncate(config.agents as usize);
        cells
    }

    /// Fisher-Yates over the first `count` slots.
    fn shuffle(values: &mut [u32], count: u32, purpose: Purpose, draws: Draws) {
        let len = u32::try_from(values.len()).expect("a world's cells fit u32");
        for slot in 0..count {
            let other = slot + draws.below(purpose, slot, len - slot);
            values.swap(slot as usize, other as usize);
        }
    }

    /// Capacity falls linearly to zero at two fifths of the world's side from the nearest peak.
    fn terrace(config: &Config, x: u32, y: u32) -> u32 {
        let (width, height) = (u128::from(config.width), u128::from(config.height));
        let capacity = u128::from(config.capacity);
        let nearest = [[3, 7], [7, 3]]
            .map(|[px, py]| {
                let dx = u128::from(x).abs_diff(px * width / 10) * height;
                let dy = u128::from(y).abs_diff(py * height / 10) * width;
                dx * dx + dy * dy
            })
            .into_iter()
            .min()
            .expect("two peaks");
        // capacity * (distance / side) / (2 / 5), with every division under one square root.
        let area = width * height;
        let drop = (capacity * capacity * nearest * 25 / (4 * area * area)).isqrt();
        u32::try_from(capacity.saturating_sub(drop)).expect("at most the peak capacity")
    }
}
