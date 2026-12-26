use sugarscape_engine::{Draws, Purpose};

/// Uniform in `0..limit`, with bias below `limit / 2^64`.
pub(crate) fn below(draws: Draws, purpose: Purpose, tick: u32, entity: u32, limit: u64) -> u64 {
    let scaled = u128::from(draws.value(purpose, tick, entity)) * u128::from(limit);
    u64::try_from(scaled >> 64).expect("a scaled draw is below its limit")
}

/// Put values in a random order.
pub(crate) fn shuffle(values: &mut [u32], draws: Draws, purpose: Purpose, tick: u32) {
    for last in (1..values.len()).rev() {
        let entity = u32::try_from(last).expect("lists are indexed by u32");
        let other = below(draws, purpose, tick, entity, u64::from(entity) + 1);
        values.swap(last, usize::try_from(other).expect("no longer than the list"));
    }
}
