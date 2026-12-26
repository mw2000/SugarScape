use serde::{Deserialize, Serialize};
use sugarscape_engine::{Draws, Purpose};

use crate::shuffle::{below, shuffle};

/// Where the discontented go.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Move {
    /// To the nearest empty cell where they would be content, by steps along rows and columns, or
    /// nowhere if there is none. Among equally near cells the lowest index wins.
    Nearest,
    /// To any empty cell, without looking first.
    Random,
}

/// A board and the people who will live on it.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Board {
    /// Rows.
    pub rows: u32,
    /// Cells per row. The board has edges.
    pub columns: u32,
    /// People, half of each color. The first color gets the odd one.
    pub people: u32,
    /// Fewest neighbors of their own color that people with 1, 2, ... 8 neighbors accept. Whoever
    /// has no neighbors is content.
    pub demand: [u32; 8],
    /// Where the discontented go.
    #[serde(rename = "move")]
    pub rule: Move,
}

impl Board {
    /// Most cells.
    pub const CELLS_MAX: u64 = 1 << 20;

    fn validate(&self) -> Result<(), &'static str> {
        let cells = u64::from(self.rows) * u64::from(self.columns);
        let checks = [
            ((1..=Self::CELLS_MAX).contains(&cells), "board out of range"),
            (self.people >= 1 && u64::from(self.people) < cells, "people need an empty cell"),
            (self.demand.iter().zip(1..).all(|(&least, all)| least <= all), "impossible demand"),
        ];
        checks.iter().find(|(holds, _)| !holds).map_or(Ok(()), |(_, broken)| Err(broken))
    }
}

/// A board in motion.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Segregation {
    board: Board,
    seed: u64,
    tick: u32,
    /// Color of whoever lives on each cell, by rows. Zero is empty.
    cells: Vec<u8>,
    /// Cell of each person.
    homes: Vec<u32>,
    /// Empty cells, between turns.
    vacant: Vacancies,
}

impl Segregation {
    /// Place everybody at random.
    ///
    /// # Errors
    ///
    /// Names the first limit that the settings break.
    pub fn new(board: Board, seed: u64) -> Result<Self, &'static str> {
        board.validate()?;
        let mut homes: Vec<u32> = (0..board.rows * board.columns).collect();
        shuffle(&mut homes, Draws(seed), Purpose::Settling, 0);
        let mut cells = vec![0; homes.len()];
        homes.truncate(board.people as usize);
        for (person, &home) in homes.iter().enumerate() {
            cells[home as usize] = if person % 2 == 0 { 1 } else { 2 };
        }
        let vacant = Vacancies::new(&cells);
        Ok(Self { board, seed, tick: 0, cells, homes, vacant })
    }

    /// Give everybody one turn, in random order, in which the discontented move. Gives the number
    /// of moves; without any, nothing will ever move again if people look before they go.
    ///
    /// # Panics
    ///
    /// Panics if anybody is lost.
    pub fn step(&mut self) -> u32 {
        let (draws, tick) = (Draws(self.seed), self.tick);
        let mut turns: Vec<u32> = (0..self.board.people).collect();
        shuffle(&mut turns, draws, Purpose::Turn, tick);
        let mut moves = 0;
        for person in turns {
            let home = self.homes[person as usize];
            let color = self.cells[home as usize];
            if self.accepts(home, color) {
                continue;
            }
            // Nobody is their own neighbor at the place they move to.
            self.cells[home as usize] = 0;
            let place = match self.board.rule {
                Move::Nearest => self.nearest(home, color),
                Move::Random => {
                    let count = self.cells.len() - self.homes.len();
                    let draw = below(draws, Purpose::Search, tick, person, count as u64);
                    Some(self.vacant.nth(u32::try_from(draw).expect("fewer than the cells")))
                }
            };
            let place = place.unwrap_or(home);
            if place != home {
                self.vacant.change(place, false);
                self.vacant.change(home, true);
            }
            self.cells[place as usize] = color;
            self.homes[person as usize] = place;
            moves += u32::from(place != home);
        }
        self.tick += 1;
        let settled = self.cells.iter().filter(|&&color| color > 0).count();
        assert_eq!(settled, self.homes.len(), "one person per cell");
        moves
    }

    fn vacancies(&self) -> impl Iterator<Item = u32> + Clone {
        (0_u32..).zip(&self.cells).filter(|(_, color)| **color == 0).map(|(cell, _)| cell)
    }

    fn nearest(&self, home: u32, color: u8) -> Option<u32> {
        let columns = self.board.columns;
        let distance = |cell: u32| {
            (cell / columns).abs_diff(home / columns) + (cell % columns).abs_diff(home % columns)
        };
        let content = self.vacancies().filter(|&cell| cell != home && self.accepts(cell, color));
        content.min_by_key(|&cell| (distance(cell), cell))
    }

    fn accepts(&self, cell: u32, color: u8) -> bool {
        let [like, unlike] = self.neighbors(cell, color);
        let all = (like + unlike) as usize;
        all == 0 || like >= self.board.demand[all - 1]
    }

    /// Neighbors of the same and of the other color, among the eight cells around.
    fn neighbors(&self, cell: u32, color: u8) -> [u32; 2] {
        let Board { rows, columns, .. } = self.board;
        let (row, column) = (cell / columns, cell % columns);
        let mut counts = [0; 2];
        for y in row.saturating_sub(1)..(row + 2).min(rows) {
            for x in column.saturating_sub(1)..(column + 2).min(columns) {
                let other = self.cells[(y * columns + x) as usize];
                if other > 0 && (y, x) != (row, column) {
                    counts[usize::from(other != color)] += 1;
                }
            }
        }
        counts
    }

    /// Neighbors of the same and of the other color, for every person.
    pub fn surroundings(&self) -> impl Iterator<Item = [u32; 2]> {
        self.homes.iter().map(|&home| self.neighbors(home, self.cells[home as usize]))
    }

    /// Color of whoever lives on each cell, by rows: 1, 2, or 0 for nobody.
    #[must_use]
    pub fn cells(&self) -> &[u8] {
        &self.cells
    }

    /// Completed ticks.
    #[must_use]
    pub fn tick(&self) -> u32 {
        self.tick
    }
}

/// Empty cells as a Fenwick tree of counts, so that the empty cell of some rank in row-major order
/// is found without scanning the board.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Vacancies(Vec<u32>);

impl Vacancies {
    fn new(cells: &[u8]) -> Self {
        let mut tree = vec![0; cells.len() + 1];
        for (at, &color) in (1..).zip(cells) {
            tree[at] += u32::from(color == 0);
            let parent = at + (1 << at.trailing_zeros());
            if parent < tree.len() {
                tree[parent] += tree[at];
            }
        }
        Self(tree)
    }

    fn change(&mut self, cell: u32, is_empty: bool) {
        let mut at = cell as usize + 1;
        while at < self.0.len() {
            if is_empty {
                self.0[at] += 1;
            } else {
                self.0[at] -= 1;
            }
            at += 1 << at.trailing_zeros();
        }
    }

    /// The empty cell with `rank` empty cells before it.
    fn nth(&self, mut rank: u32) -> u32 {
        let tree = &self.0;
        let (mut at, mut step) = (0, 1 << (tree.len() - 1).ilog2());
        while step > 0 {
            if at + step < tree.len() && tree[at + step] <= rank {
                at += step;
                rank -= tree[at];
            }
            step >>= 1;
        }
        assert!(at < tree.len() - 1, "fewer empty cells than the rank");
        u32::try_from(at).expect("cells are indexed by u32")
    }
}
