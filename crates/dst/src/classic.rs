use serde_json::json;
use sugarscape_classics::{Board, Exchange, Market, Move, Rule, Segregation};

use crate::{Case, Random};

/// The published models against their rules, restated here without their code.
#[derive(Debug)]
pub struct Classic;

impl Classic {
    /// Attack each model once.
    pub fn run(case: &mut Case, random: &mut Random) {
        Self::pair(case, random);
        Self::town(case, random);
    }

    /// Two people always meet each other, so both possible outcomes of a tick are known.
    fn pair(case: &mut Case, random: &mut Random) {
        let rule = match random.below(3) {
            0 => Rule::Pool,
            _ => Rule::Stake(random.within(1, Market::STAKE_MAX)),
        };
        let tax = [0, random.within(1, Market::TAX_MAX)][random.below(2) as usize];
        let market = Market { people: 2, money: random.within(1, 5_000), rule, tax };
        case.input = json!({ "exchange": market });
        let mut exchange = Exchange::new(market, case.config.seed).expect("within the limits");
        for _ in 0..20 {
            let (before, pot) = (exchange.money().to_vec(), exchange.pot());
            exchange.step();
            let total = before[0] + before[1];
            let possible: Vec<u64> = match rule {
                Rule::Pool => (0..=total).collect(),
                Rule::Stake(share) => {
                    let bet = before[0].min(before[1]) * u64::from(share) / 10_000;
                    vec![before[0] + bet, before[0] - bet]
                }
            };
            let is_reached = possible.into_iter().any(|first| {
                let met = [first, total - first];
                let due = met.map(|money| money * u64::from(tax) / 1_000_000);
                let collected = if tax > 0 { pot + due[0] + due[1] } else { 0 };
                let after = [0, 1].map(|i| met[i] - due[i] + collected / 2);
                exchange.money() == after && exchange.pot() == collected % 2
            });
            assert!(is_reached, "no outcome of a meeting leads from {before:?} to this");
        }
    }

    fn town(case: &mut Case, random: &mut Random) {
        let (rows, columns) = (random.within(1, 9), random.within(2, 9));
        let people = random.within(1, rows * columns - 1);
        let mut demand = [0; 8];
        for (least, all) in demand.iter_mut().zip(1..) {
            *least = random.below(all + 1);
        }
        let rule = [Move::Nearest, Move::Random][random.below(2) as usize];
        let board = Board { rows, columns, people, demand, rule };
        case.input = json!({ "segregation": board });
        let mut town = Segregation::new(board, case.config.seed).expect("within the limits");
        for _ in 0..10 {
            let before = town.clone();
            let moves = town.step();
            for color in [1, 2] {
                let count = |town: &Segregation| -> u32 {
                    town.cells().iter().map(|&c| u32::from(c == color)).sum()
                };
                assert_eq!(count(&town), count(&before), "somebody changed color");
            }
            let mut listed: Vec<_> = town.surroundings().collect();
            let mut counted = Self::surroundings(town.cells(), columns);
            listed.sort_unstable();
            counted.sort_unstable();
            assert_eq!(listed, counted, "neighbors are miscounted");
            if moves == 0 {
                assert_eq!(town.cells(), before.cells(), "a move was not counted");
                Self::is_settled(&board, town.cells());
            }
        }
    }

    /// Like and unlike neighbors of everybody, by comparing all pairs of cells.
    fn surroundings(cells: &[u8], columns: u32) -> Vec<[u32; 2]> {
        let people = || (0..).zip(cells).filter(|(_, color)| **color > 0);
        let seen = |cell: u32, color: u8| {
            let mut counts = [0, 0];
            for (other, &theirs) in people().filter(|(other, _)| *other != cell) {
                if Self::touch(cell, other, columns) {
                    counts[usize::from(theirs != color)] += 1;
                }
            }
            counts
        };
        people().map(|(cell, &color)| seen(cell, color)).collect()
    }

    fn touch(a: u32, b: u32, columns: u32) -> bool {
        (a / columns).abs_diff(b / columns) <= 1 && (a % columns).abs_diff(b % columns) <= 1
    }

    /// If nobody moved, everyone is content, or no empty cell would make them so.
    fn is_settled(board: &Board, cells: &[u8]) {
        for home in (0..cells.len()).filter(|&cell| cells[cell] > 0) {
            let mut without = cells.to_vec();
            let color = std::mem::take(&mut without[home]);
            let is_content = |cell: usize| {
                let mut with = without.clone();
                with[cell] = color;
                let index = with[..cell].iter().filter(|&&c| c > 0).count();
                let [like, unlike] = Self::surroundings(&with, board.columns)[index];
                like + unlike == 0 || like >= board.demand[(like + unlike) as usize - 1]
            };
            let is_stuck = || {
                let mut empty = (0..cells.len()).filter(|&cell| cells[cell] == 0);
                board.rule == Move::Nearest && !empty.any(is_content)
            };
            assert!(is_content(home) || is_stuck(), "a discontented person stayed");
        }
    }
}
