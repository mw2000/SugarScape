use std::cmp::Reverse;

use serde_json::json;
use sugarscape_classics::{
    Board, Colony, Exchange, Fate, Forager, Ledger, Market, Move, Rule, Segregation, Sugarscape,
};

use crate::{Case, Random};

/// The published models against their rules, restated here without their code.
#[derive(Debug)]
pub struct Classic;

impl Classic {
    /// Attack each model once.
    pub fn run(case: &mut Case, random: &mut Random) {
        Self::pair(case, random);
        Self::town(case, random);
        Self::scape(case, random);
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

    /// The book's sugarscape, replayed move by move from the turns it reports.
    fn scape(case: &mut Case, random: &mut Random) {
        let mut range = |least: u32, most: u32, small: u32| {
            if random.below(8) == 0 {
                return [most; 2];
            }
            let low = random.within(least, small);
            [low, random.within(low, small)]
        };
        let colony = Colony {
            people: 0,
            vision: range(1, Colony::VISION_MAX, Colony::VISION_MAX),
            metabolism: range(1, Colony::METABOLISM_MAX, 6),
            endowment: range(0, Colony::ENDOWMENT_MAX, 30),
            lifespan: None,
            growback: 1,
        };
        let cells = Sugarscape::SIDE * Sugarscape::SIDE;
        let people = match random.below(8) {
            0 => 1,
            1 => cells,
            _ => random.within(1, 300),
        };
        let lifespan = (random.below(2) == 0).then(|| [random.within(1, 12), 12]);
        let growback = random.within(1, Colony::GROWBACK_MAX);
        let colony = Colony { people, lifespan, growback, ..colony };
        case.input = json!({ "sugarscape": colony });
        let mut scape = Sugarscape::new(colony, case.config.seed).expect("within the limits");
        assert_eq!(scape.sugar(), Sugarscape::capacity(), "the land starts full");
        assert_eq!(scape.foragers().len(), people as usize, "founders are missing");
        let mut taken = vec![false; cells as usize];
        for forager in scape.foragers() {
            Self::is_newcomer(&colony, forager, &mut taken);
        }
        let endowed = scape.foragers().iter().map(|forager| forager.sugar).sum();
        assert_eq!(scape.ledger(), Ledger { endowed, ..Ledger::default() }, "a founding entry");
        for _ in 0..8 {
            let before = scape.clone();
            scape.step();
            Self::replay(&before, &scape);
        }
    }

    /// Rules G, M and R, restated: the land grows back, each forager in the reported order takes
    /// the nearest of the richest cells it may choose, and the dead are replaced on free cells.
    fn replay(before: &Sugarscape, after: &Sugarscape) {
        let colony = *before.colony();
        let alpha = u8::try_from(colony.growback).expect("a small growback");
        let capacity = Sugarscape::capacity().iter();
        let mut land: Vec<u8> = before
            .sugar()
            .iter()
            .zip(capacity)
            .map(|(&level, &most)| (level + alpha).min(most))
            .collect();
        let total = |levels: &[u8]| levels.iter().map(|&level| u64::from(level)).sum::<u64>();
        let mut entry = Ledger { grown: total(&land) - total(before.sugar()), ..Ledger::default() };
        let mut people: Vec<Option<Forager>> =
            before.foragers().iter().copied().map(Some).collect();
        let mut taken = vec![false; land.len()];
        for forager in before.foragers() {
            taken[forager.cell as usize] = true;
        }
        let mut order: Vec<u32> = after.turns().iter().map(|turn| turn.forager).collect();
        order.sort_unstable();
        let everyone = (0..).take(people.len());
        assert!(order.iter().copied().eq(everyone), "turns are not one per forager");
        let mut dead = Vec::new();
        for turn in after.turns() {
            let mut forager = people[turn.forager as usize].expect("each moves once");
            assert_eq!(turn.from, forager.cell, "a move from elsewhere");
            let is_best = Self::is_best(&land, &taken, &forager, turn.to);
            assert!(is_best, "{turn:?} is not the nearest cell with the most sugar");
            let harvest = std::mem::take(&mut land[turn.to as usize]);
            assert_eq!(turn.harvest, u32::from(harvest), "a harvest of what was not there");
            taken[forager.cell as usize] = false;
            forager.cell = turn.to;
            forager.age += 1;
            let held = forager.sugar + u64::from(harvest);
            let metabolism = u64::from(forager.metabolism);
            entry.eaten += held.min(metabolism);
            forager.sugar = held.saturating_sub(metabolism);
            let fate = match forager.lifespan {
                _ if forager.sugar == 0 => Fate::Starves,
                Some(lifespan) if forager.age == lifespan => Fate::Ages,
                _ => Fate::Lives,
            };
            assert_eq!(turn.fate, fate, "{forager:?} met the wrong fate");
            if fate == Fate::Lives {
                taken[forager.cell as usize] = true;
                people[turn.forager as usize] = Some(forager);
            } else {
                entry.buried += forager.sugar;
                people[turn.forager as usize] = None;
                dead.push(turn.forager as usize);
            }
        }
        if colony.lifespan.is_some() {
            for index in dead {
                let newcomer = after.foragers()[index];
                Self::is_newcomer(&colony, &newcomer, &mut taken);
                entry.endowed += newcomer.sugar;
                people[index] = Some(newcomer);
            }
        }
        let living: Vec<Forager> = people.into_iter().flatten().collect();
        assert_eq!(after.foragers(), living, "the living differ");
        assert_eq!(after.sugar(), land, "the land differs");
        let [was, is] = [before.ledger(), after.ledger()];
        let change = Ledger {
            grown: is.grown - was.grown,
            endowed: is.endowed - was.endowed,
            eaten: is.eaten - was.eaten,
            buried: is.buried - was.buried,
        };
        assert_eq!(change, entry, "the ledger differs");
        assert_eq!(after.tick(), before.tick() + 1);
    }

    /// Whether `to` is the nearest of the cells with the most sugar that a forager may move to.
    fn is_best(land: &[u8], taken: &[bool], forager: &Forager, to: u32) -> bool {
        let choices = Self::choices(land, taken, forager);
        let rank = |(_, level, distance): (u32, u8, u32)| (level, Reverse(distance));
        let best = choices.clone().map(rank).max().expect("its own cell");
        choices.into_iter().any(|choice| choice.0 == to && rank(choice) == best)
    }

    /// Cells that a forager may move to, with their sugar and distance: its own, and the free ones
    /// on its row or column within its vision, measured around the torus.
    fn choices<'a>(
        land: &'a [u8],
        taken: &'a [bool],
        forager: &'a Forager,
    ) -> impl Iterator<Item = (u32, u8, u32)> + Clone + 'a {
        let side = Sugarscape::SIDE;
        let apart = move |a: u32, b: u32| a.abs_diff(b).min(side - a.abs_diff(b));
        let (row, column) = (forager.cell / side, forager.cell % side);
        let across = (0..side).map(move |x| row * side + x);
        let down = (0..side).filter(move |&y| y != row).map(move |y| y * side + column);
        across
            .chain(down)
            .map(move |cell| (cell, apart(cell / side, row) + apart(cell % side, column)))
            .filter(move |&(cell, distance)| {
                cell == forager.cell || (!taken[cell as usize] && distance <= forager.vision)
            })
            .map(|(cell, distance)| (cell, land[cell as usize], distance))
    }

    /// Somebody who has just arrived: of age zero, with traits in range, on a free cell.
    fn is_newcomer(colony: &Colony, forager: &Forager, taken: &mut [bool]) {
        let inside =
            |value: u64, [low, high]: [u32; 2]| (low.into()..=high.into()).contains(&value);
        assert!(inside(forager.vision.into(), colony.vision), "vision out of range");
        assert!(inside(forager.metabolism.into(), colony.metabolism), "metabolism out of range");
        assert!(inside(forager.sugar, colony.endowment), "endowment out of range");
        let lifespan = forager.lifespan.zip(colony.lifespan);
        assert!(
            lifespan.is_none_or(|(span, range)| inside(span.into(), range)),
            "lifespan out of range"
        );
        assert_eq!(
            forager.lifespan.is_some(),
            colony.lifespan.is_some(),
            "a lifespan without rule R"
        );
        assert_eq!(forager.age, 0, "a newcomer with an age");
        let cell = &mut taken[forager.cell as usize];
        assert!(!std::mem::replace(cell, true), "two foragers on one cell");
    }
}
