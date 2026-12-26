use serde::{Deserialize, Serialize};
use sugarscape_engine::{Draws, Purpose};

use crate::shuffle::{below, shuffle};

/// Cells along each side of the torus.
const SIDE: u32 = 50;
const CELLS: usize = (SIDE * SIDE) as usize;

/// Peaks, as row from the north and column. In half cells, because both lie between cells.
const PEAKS: [[i32; 2]; 2] = [[19, 77], [67, 29]];
/// Distances from the nearer peak within which a cell holds at least 1, 2, 3, and 4, in cells.
const TERRACES: [i32; 4] = [24, 16, 11, 6];

/// Capacities by rows from the north: round terraces that approximate the book's Figure II-1.
/// They do not continue around the torus.
const CAPACITY: [u8; CELLS] = {
    let mut capacity = [0; CELLS];
    let (mut cell, mut row) = (0, 0);
    while cell < CELLS {
        let mut column = 0;
        while column < SIDE.cast_signed() {
            let mut level = 0;
            while level < TERRACES.len() && is_within(row, column, TERRACES[level]) {
                level += 1;
                capacity[cell] += 1;
            }
            (cell, column) = (cell + 1, column + 1);
        }
        row += 1;
    }
    capacity
};

/// Whether a cell lies within a distance of either peak.
const fn is_within(row: i32, column: i32, distance: i32) -> bool {
    let mut peak = 0;
    while peak < PEAKS.len() {
        let (down, across) = (2 * row - PEAKS[peak][0], 2 * column - PEAKS[peak][1]);
        if down * down + across * across <= 4 * distance * distance {
            return true;
        }
        peak += 1;
    }
    false
}

/// Who lives on the sugarscape. Every range is inclusive and drawn from uniformly, in whole units.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Colony {
    /// Founders, each on a cell of their own.
    pub people: u32,
    /// Cells that somebody sees in each of the four directions.
    pub vision: [u32; 2],
    /// Sugar that somebody burns in each move.
    pub metabolism: [u32; 2],
    /// Sugar that somebody arrives with.
    pub endowment: [u32; 2],
    /// Moves that somebody lives, if not starved first. With a lifespan the dead are replaced at
    /// once by newcomers, rule R; without one people live until they starve and are not replaced.
    #[serde(default)]
    pub lifespan: Option<[u32; 2]>,
    /// Sugar that grows back on every cell in a tick, up to its capacity: rule G with this alpha.
    #[serde(default = "Colony::growback")]
    pub growback: u32,
}

impl Colony {
    /// Most vision. Somebody who sees further than half the torus would see a cell twice.
    pub const VISION_MAX: u32 = SIDE / 2 - 1;
    /// Most metabolism.
    pub const METABOLISM_MAX: u32 = 1 << 16;
    /// Most sugar to arrive with.
    pub const ENDOWMENT_MAX: u32 = 1 << 20;
    /// Longest life.
    pub const LIFESPAN_MAX: u32 = 1 << 20;
    /// Fastest growback, which restores every cell at once: the highest capacity.
    pub const GROWBACK_MAX: u32 = 4;

    fn growback() -> u32 {
        1
    }

    fn validate(&self) -> Result<(), &'static str> {
        let within = |[low, high]: [u32; 2], least: u32, most: u32| {
            least <= low && low <= high && high <= most
        };
        let lifespan = self.lifespan.unwrap_or([1, 1]);
        let checks = [
            ((1..=SIDE * SIDE).contains(&self.people), "people out of range"),
            (within(self.vision, 1, Self::VISION_MAX), "vision out of range"),
            (within(self.metabolism, 1, Self::METABOLISM_MAX), "metabolism out of range"),
            (within(self.endowment, 0, Self::ENDOWMENT_MAX), "endowment out of range"),
            (within(lifespan, 1, Self::LIFESPAN_MAX), "lifespan out of range"),
            ((1..=Self::GROWBACK_MAX).contains(&self.growback), "growback out of range"),
        ];
        checks.iter().find(|(holds, _)| !holds).map_or(Ok(()), |(_, broken)| Err(broken))
    }
}

/// Somebody on the sugarscape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Forager {
    /// Cell, by rows from the north.
    pub cell: u32,
    /// Cells seen in each of the four directions.
    pub vision: u32,
    /// Sugar burned in each move.
    pub metabolism: u32,
    /// Sugar held.
    pub sugar: u64,
    /// Moves made.
    pub age: u32,
    /// Moves to make, if not starved first. None lives until starved.
    pub lifespan: Option<u32>,
}

/// How a move ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fate {
    /// Alive, with sugar left.
    Lives,
    /// Dead, having burned the last of its sugar.
    Starves,
    /// Dead of age, and its sugar with it.
    Ages,
}

/// One move, in the order of the tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Turn {
    /// Index of the forager in the list before the tick.
    pub forager: u32,
    /// Cell before the move.
    pub from: u32,
    /// Cell after the move, which may be the same.
    pub to: u32,
    /// Sugar collected there.
    pub harvest: u32,
    /// How the move ended.
    pub fate: Fate,
}

/// Every unit of sugar that entered or left, since the founding. What is on the land and held by
/// the living is always the capacity of the land plus what entered, less what left.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ledger {
    /// Grown back on the land.
    pub grown: u64,
    /// Brought by founders and newcomers.
    pub endowed: u64,
    /// Burned by metabolism.
    pub eaten: u64,
    /// Held by those who died of age.
    pub buried: u64,
}

/// The sugarscape of Epstein and Axtell's Chapter II, under rules G, M and optionally R.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sugarscape {
    colony: Colony,
    seed: u64,
    tick: u32,
    /// Sugar on each cell.
    sugar: Vec<u8>,
    occupied: Vec<bool>,
    foragers: Vec<Forager>,
    /// Moves of the last tick.
    turns: Vec<Turn>,
    ledger: Ledger,
}

impl Sugarscape {
    /// Cells along each side of the torus.
    pub const SIDE: u32 = SIDE;

    /// Fill every cell to its capacity, and place the founders on distinct random cells.
    ///
    /// # Errors
    ///
    /// Names the first limit that the settings break.
    pub fn new(colony: Colony, seed: u64) -> Result<Self, &'static str> {
        colony.validate()?;
        let mut cells: Vec<u32> = (0..SIDE * SIDE).collect();
        // Founding draws are keyed by tick 0, and those of tick t by t.
        shuffle(&mut cells, Draws(seed), Purpose::Landing, 0);
        let mut scape = Self {
            colony,
            seed,
            tick: 0,
            sugar: CAPACITY.to_vec(),
            occupied: vec![false; CELLS],
            foragers: Vec::with_capacity(colony.people as usize),
            turns: Vec::with_capacity(colony.people as usize),
            ledger: Ledger::default(),
        };
        for (founder, &cell) in (0..).zip(&cells[..colony.people as usize]) {
            let forager = scape.arrive(cell, 0, founder);
            scape.foragers.push(forager);
        }
        scape.audit();
        Ok(scape)
    }

    /// Grow sugar back; let everybody move once, one after another in a new random order, and die
    /// at once if starved or old; then, under rule R, put a newcomer on a random free cell for
    /// each of the dead, in the order of their deaths.
    ///
    /// # Panics
    ///
    /// Panics if sugar appears or disappears, or two foragers share a cell.
    pub fn step(&mut self) {
        let (draws, tick) = (Draws(self.seed), self.tick + 1);
        for (level, &capacity) in self.sugar.iter_mut().zip(&CAPACITY) {
            let grown = (u32::from(*level) + self.colony.growback).min(capacity.into());
            self.ledger.grown += u64::from(grown) - u64::from(*level);
            *level = u8::try_from(grown).expect("no more than a capacity");
        }
        let mut order: Vec<u32> = (0..).take(self.foragers.len()).collect();
        shuffle(&mut order, draws, Purpose::Activation, tick);
        self.turns.clear();
        for (turn, forager) in (0..).zip(order) {
            let done =
                self.move_one(forager, |count| below(draws, Purpose::Tie, tick, turn, count));
            self.turns.push(done);
        }
        if self.colony.lifespan.is_some() {
            let dead = self.turns.iter().filter(|turn| turn.fate != Fate::Lives);
            for (birth, forager) in (0..).zip(dead.map(|turn| turn.forager).collect::<Vec<_>>()) {
                let vacant = self.occupied.iter().filter(|&&taken| !taken).count();
                let landing = below(draws, Purpose::Landing, tick, birth, vacant as u64);
                let skip = usize::try_from(landing).expect("fewer than the cells");
                let mut free = (0..).zip(&self.occupied).filter(|(_, taken)| !**taken);
                let (cell, _) = free.nth(skip).expect("a cell for each of the dead");
                self.foragers[forager as usize] = self.arrive(cell, tick, birth);
            }
        } else {
            let mut fates = self.turns.clone();
            fates.sort_unstable_by_key(|turn| turn.forager);
            let mut fates = fates.into_iter();
            self.foragers.retain(|_| fates.next().is_some_and(|turn| turn.fate == Fate::Lives));
        }
        self.tick = tick;
        self.audit();
    }

    /// Rule M for one forager: of the free cells it sees and its own, go to the nearest of those
    /// with the most sugar, chosen by `tie` among equals, collect it all, and burn its metabolism.
    fn move_one(&mut self, index: u32, tie: impl FnOnce(u64) -> u64) -> Turn {
        let forager = &mut self.foragers[index as usize];
        let from = forager.cell;
        let (best, count) = Self::best(&self.sugar, &self.occupied, from, forager.vision);
        let to = best[usize::try_from(tie(count as u64)).expect("below the count")];
        let harvest = std::mem::take(&mut self.sugar[to as usize]);
        let held = forager.sugar + u64::from(harvest);
        let metabolism = u64::from(forager.metabolism);
        forager.age += 1;
        let fate = if held <= metabolism {
            Fate::Starves
        } else if forager.lifespan.is_some_and(|lifespan| forager.age >= lifespan) {
            Fate::Ages
        } else {
            Fate::Lives
        };
        self.ledger.eaten += held.min(metabolism);
        forager.sugar = held.saturating_sub(metabolism);
        forager.cell = to;
        self.occupied[from as usize] = false;
        if fate == Fate::Lives {
            self.occupied[to as usize] = true;
        } else {
            self.ledger.buried += std::mem::take(&mut forager.sugar);
        }
        Turn { forager: index, from, to, harvest: harvest.into(), fate }
    }

    /// The nearest of the cells with the most sugar, among `cell` and the free cells within
    /// `vision` along its row and column. Up to four, one in each direction.
    fn best(sugar: &[u8], occupied: &[bool], cell: u32, vision: u32) -> ([u32; 4], usize) {
        let (row, column) = (cell / SIDE, cell % SIDE);
        let (mut best, mut count) = ([cell; 4], 1);
        let (mut most, mut nearest) = (sugar[cell as usize], 0);
        for distance in 1..=vision {
            let around = [
                (row + SIDE - distance) % SIDE * SIDE + column,
                row * SIDE + (column + distance) % SIDE,
                (row + distance) % SIDE * SIDE + column,
                row * SIDE + (column + SIDE - distance) % SIDE,
            ];
            for seen in around.into_iter().filter(|&seen| !occupied[seen as usize]) {
                let level = sugar[seen as usize];
                if level > most {
                    (most, nearest, best[0], count) = (level, distance, seen, 1);
                } else if level == most && distance == nearest {
                    best[count] = seen;
                    count += 1;
                }
            }
        }
        (best, count)
    }

    /// Somebody new on a free cell, with traits drawn for one tick and arrival.
    fn arrive(&mut self, cell: u32, tick: u32, arrival: u32) -> Forager {
        assert!(!self.occupied[cell as usize], "one forager per cell");
        let draws = Draws(self.seed);
        let within = |purpose, [low, high]: [u32; 2]| {
            let offset = below(draws, purpose, tick, arrival, u64::from(high - low) + 1);
            low + u32::try_from(offset).expect("within the range")
        };
        let sugar = within(Purpose::Endowment, self.colony.endowment).into();
        let lifespan = self.colony.lifespan.map(|range| within(Purpose::Span, range));
        self.occupied[cell as usize] = true;
        self.ledger.endowed += sugar;
        Forager {
            cell,
            vision: within(Purpose::Sight, self.colony.vision),
            metabolism: within(Purpose::Burning, self.colony.metabolism),
            sugar,
            age: 0,
            lifespan,
        }
    }

    fn audit(&self) {
        let land: u64 = self.sugar.iter().map(|&level| u64::from(level)).sum();
        let held: u64 = self.foragers.iter().map(|forager| forager.sugar).sum();
        let capacity: u64 = CAPACITY.iter().map(|&level| u64::from(level)).sum();
        let Ledger { grown, endowed, eaten, buried } = self.ledger;
        assert_eq!(land + held + eaten + buried, capacity + grown + endowed, "sugar is conserved");
        let taken = self.occupied.iter().filter(|&&taken| taken).count();
        assert_eq!(taken, self.foragers.len(), "one forager per cell");
    }

    /// Capacity of each cell, by rows from the north. Approximates the book's Figure II-1.
    #[must_use]
    pub fn capacity() -> &'static [u8] {
        &CAPACITY
    }

    /// Settings.
    #[must_use]
    pub fn colony(&self) -> &Colony {
        &self.colony
    }

    /// Sugar on each cell, by rows from the north.
    #[must_use]
    pub fn sugar(&self) -> &[u8] {
        &self.sugar
    }

    /// The living. Under rule R a newcomer takes the place in this list of the one it replaces;
    /// otherwise the dead leave it and the rest keep their order.
    #[must_use]
    pub fn foragers(&self) -> &[Forager] {
        &self.foragers
    }

    /// Moves of the last tick, in the order they were made.
    #[must_use]
    pub fn turns(&self) -> &[Turn] {
        &self.turns
    }

    /// Sugar that entered and left.
    #[must_use]
    pub fn ledger(&self) -> Ledger {
        self.ledger
    }

    /// Completed ticks.
    #[must_use]
    pub fn tick(&self) -> u32 {
        self.tick
    }
}
