use serde::{Deserialize, Serialize};
use sugarscape_engine::{Draws, Purpose};

use crate::shuffle::{below, shuffle};

/// What two people do when they meet.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Rule {
    /// Put all their money together and divide it at random.
    Pool,
    /// Bet a share of the poorer one's money, in basis points, on a fair coin. Rounded down.
    Stake(u32),
}

/// People who only exchange money.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Market {
    /// Number of people.
    pub people: u32,
    /// Money each starts with.
    pub money: u32,
    /// What happens in a meeting.
    pub rule: Rule,
    /// Share of everyone's money collected each tick, in millionths, and paid back in equal parts.
    #[serde(default)]
    pub tax: u32,
}

impl Market {
    /// Most people.
    pub const PEOPLE_MAX: u32 = 1 << 24;
    /// One whole, in basis points.
    pub const STAKE_MAX: u32 = 10_000;
    /// One whole, in millionths.
    pub const TAX_MAX: u32 = 1_000_000;

    fn validate(&self) -> Result<(), &'static str> {
        let checks = [
            ((2..=Self::PEOPLE_MAX).contains(&self.people), "people out of range"),
            (self.money >= 1, "money must be positive"),
            (
                !matches!(self.rule, Rule::Stake(share) if !(1..=Self::STAKE_MAX).contains(&share)),
                "stake out of range",
            ),
            (self.tax <= Self::TAX_MAX, "tax out of range"),
        ];
        checks.iter().find(|(holds, _)| !holds).map_or(Ok(()), |(_, broken)| Err(broken))
    }
}

/// A market in motion.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exchange {
    market: Market,
    seed: u64,
    tick: u32,
    money: Vec<u64>,
    /// Collected money that did not divide evenly. Paid out as soon as it does.
    pot: u64,
    /// People in the order of their last meetings: neighbors in the list met.
    order: Vec<u32>,
}

impl Exchange {
    /// Found a market.
    ///
    /// # Errors
    ///
    /// Names the first limit that the settings break.
    pub fn new(market: Market, seed: u64) -> Result<Self, &'static str> {
        market.validate()?;
        let money = vec![market.money.into(); market.people as usize];
        Ok(Self { market, seed, tick: 0, money, pot: 0, order: (0..market.people).collect() })
    }

    /// Let everyone meet one other person, chosen at random, and then tax. With an odd number of
    /// people one stays alone.
    ///
    /// # Panics
    ///
    /// Panics if money appears or disappears.
    pub fn step(&mut self) {
        let (draws, tick) = (Draws(self.seed), self.tick);
        shuffle(&mut self.order, draws, Purpose::Pairing, tick);
        for pair in self.order.as_chunks::<2>().0 {
            let [a, b] = pair.map(|person| person as usize);
            let (left, right) = (self.money[a], self.money[b]);
            let draw = |limit| below(draws, Purpose::Bet, tick, pair[0], limit);
            let after = match self.market.rule {
                Rule::Pool => draw(left + right + 1),
                Rule::Stake(share) => {
                    let whole = u128::from(Market::STAKE_MAX);
                    let bet = u128::from(left.min(right)) * u128::from(share) / whole;
                    let bet = u64::try_from(bet).expect("a share of the money");
                    if draw(2) == 0 { left + bet } else { left - bet }
                }
            };
            self.money[a] = after;
            self.money[b] = left + right - after;
        }
        self.redistribute();
        self.tick += 1;
        let total = u64::from(self.market.people) * u64::from(self.market.money);
        assert_eq!(self.money.iter().sum::<u64>() + self.pot, total, "money is conserved");
    }

    fn redistribute(&mut self) {
        if self.market.tax == 0 {
            return;
        }
        for money in &mut self.money {
            let whole = u128::from(Market::TAX_MAX);
            let due = u128::from(*money) * u128::from(self.market.tax) / whole;
            let due = u64::try_from(due).expect("a share of the money");
            *money -= due;
            self.pot += due;
        }
        let people = u64::from(self.market.people);
        for money in &mut self.money {
            *money += self.pot / people;
        }
        self.pot %= people;
    }

    /// Money by person.
    #[must_use]
    pub fn money(&self) -> &[u64] {
        &self.money
    }

    /// Money collected and not yet paid out. Always less than one unit per person.
    #[must_use]
    pub fn pot(&self) -> u64 {
        self.pot
    }

    /// Completed ticks.
    #[must_use]
    pub fn tick(&self) -> u32 {
        self.tick
    }
}
