/// What a draw decides. Distinct purposes never share a value.
#[derive(Clone, Copy, Debug)]
pub enum Purpose {
    /// A founder's cell.
    Placement = 1,
    /// A founder's vision.
    Vision = 2,
    /// A founder's sugar metabolism.
    Metabolism = 3,
    /// Precedence when agents want the same cell.
    Priority = 4,
    /// Order of the cells in scattered sugar.
    Terrain = 5,
    /// A founder's lifespan.
    Lifespan = 6,
    /// A founder's spice metabolism.
    Spice = 7,
    /// Order of the cells in scattered spice.
    SpiceTerrain = 8,
    /// Precedence in barter.
    Trade = 9,
    /// Precedence in choosing a partner.
    Mating = 10,
    /// Which parent a newborn takes each trait from, one bit per trait.
    Heredity = 11,
    /// Precedence among equal prices.
    Auction = 12,
    /// Precedence among workers who ask for the same wage.
    Labor = 13,
    /// Precedence among firms, in hiring and in selling.
    Industry = 14,
    /// Who takes over a firm without an heir. The entity is the firm.
    Succession = 15,
    /// Precedence among those who can found a firm.
    Founding = 16,
    /// Who meets whom in a model of exchange.
    Pairing = 17,
    /// Outcome of a meeting.
    Bet = 18,
    /// First homes on a checkerboard.
    Settling = 19,
    /// Order of turns on a checkerboard.
    Turn = 20,
    /// Where someone moves without looking.
    Search = 21,
    /// A founder's age, where ages are mixed.
    Age = 22,
    /// Where a design for an experiment puts its points.
    Design = 23,
    /// Which samples a bootstrap resample takes.
    Bootstrap = 24,
    /// Precedence among directions with equally good cells, 16 bits for each.
    Direction = 25,
    /// Precedence among equally good cells for a newborn. The entity is the cell.
    Cradle = 26,
    /// Where somebody arrives on the book's sugarscape.
    Landing = 27,
    /// Vision of somebody on the book's sugarscape.
    Sight = 28,
    /// Metabolism of somebody on the book's sugarscape.
    Burning = 29,
    /// Sugar that somebody brings to the book's sugarscape.
    Endowment = 30,
    /// Lifespan of somebody on the book's sugarscape.
    Span = 31,
    /// Order of moves on the book's sugarscape.
    Activation = 32,
    /// Which of the equally good cells somebody on the book's sugarscape takes.
    Tie = 33,
}

/// Counter-based randomness: a pure function of seed, purpose, tick, and entity.
#[derive(Clone, Copy, Debug)]
pub struct Draws(pub u64);

impl Draws {
    /// All 64 bits of a draw.
    #[must_use]
    pub fn value(self, purpose: Purpose, tick: u32, entity: u32) -> u64 {
        self.stream(purpose).value(tick, entity)
    }

    /// The draws for one purpose, for loops that take many of them.
    pub(crate) fn stream(self, purpose: Purpose) -> Stream {
        Stream(Self::mix(Self::mix(self.0) ^ purpose as u64))
    }

    /// Uniform in `0..limit`, with bias below `limit / 2^64`.
    pub(crate) fn below(self, purpose: Purpose, entity: u32, limit: u32) -> u32 {
        let scaled = u128::from(self.value(purpose, 0, entity)) * u128::from(limit);
        u32::try_from(scaled >> 64).expect("a scaled draw is below its limit")
    }

    /// Uniform in an inclusive range.
    pub(crate) fn within(self, purpose: Purpose, entity: u32, [low, high]: [u32; 2]) -> u32 {
        low + self.below(purpose, entity, high - low + 1)
    }

    /// The `SplitMix64` output function. Wrapping is the algorithm, not an accident.
    fn mix(value: u64) -> u64 {
        let mut z = value.wrapping_add(0x9e37_79b9_7f4a_7c15);
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
}

/// The draws of one seed and purpose, mixed that far once: the same values as `Draws::value`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Stream(u64);

impl Stream {
    pub(crate) fn value(self, tick: u32, entity: u32) -> u64 {
        Draws::mix(self.0 ^ (u64::from(tick) << 32 | u64::from(entity)))
    }
}
