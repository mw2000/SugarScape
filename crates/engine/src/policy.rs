use serde::{Deserialize, Serialize};

/// How an auction sets prices once bids and asks are matched.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Auction {
    /// Everyone trades at one price that clears the market.
    Uniform,
    /// The best bid meets the best ask, and so on, each pair at its midpoint.
    Discriminatory,
}

/// A place to exchange goods for money, open to everyone wherever they are.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Market {
    /// Most auctions per good and tick. An agent buys or sells at most one unit in each.
    pub rounds: u32,
    /// Pricing rule.
    pub auction: Auction,
    /// Weight of money in agents' preferences, on the scale of metabolism.
    pub thrift: u32,
}

impl Default for Market {
    fn default() -> Self {
        Self { rounds: 8, auction: Auction::Uniform, thrift: 4 }
    }
}

/// Whose votes count how much.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Franchise {
    /// One vote per person.
    Person,
    /// One vote per unit of money held.
    Cash,
}

/// People set a flat income tax. At each assessment, those who earned less than the mean since
/// the last one want it higher, and those who earned more want it lower.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Vote {
    /// How far one vote moves the rate, in basis points.
    pub step: u32,
    /// Weight of each vote.
    pub by: Franchise,
}

/// Taxes, transfers, and the right to create money. Rates are in basis points.
///
/// Taxes round down to whole units of money. Start agents with many, or small ones vanish.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Government {
    /// Ticks between assessments of income and wealth, each followed by transfers.
    pub period: u32,
    /// Charged to buyers on top of the market price.
    pub sales_tax: u32,
    /// Marginal rates on a period's sales revenue: `[from, rate]`, by increasing `from`.
    pub income_tax: Vec<[u32; 2]>,
    /// Charged on cash each period, after income tax.
    pub wealth_tax: u32,
    /// Charged on cash that passes to heirs.
    pub estate_tax: u32,
    /// Cash promised per eligible agent and period.
    pub transfer: u32,
    /// Only agents with less cash than this are eligible. Without it everyone is: a basic income.
    pub below: Option<u32>,
    /// Most money created per period, and only to keep the promise.
    pub mint: u32,
    /// Let people vote on the income tax. Without it the rates stay as they are.
    pub vote: Option<Vote>,
}

impl Default for Government {
    fn default() -> Self {
        Self {
            period: 10,
            sales_tax: 0,
            income_tax: Vec::new(),
            wealth_tax: 0,
            estate_tax: 0,
            transfer: 0,
            below: None,
            mint: 0,
            vote: None,
        }
    }
}

impl Government {
    /// One hundred percent.
    pub const WHOLE: u32 = 10_000;
    /// Most income tax brackets.
    pub const BRACKETS_MAX: usize = 8;

    /// Whether two policies share what binds a government for good: the period, the mint, and the
    /// vote. Only then can one replace the other.
    #[must_use]
    pub fn is_bound_like(&self, other: &Self) -> bool {
        (self.period, self.mint, self.vote) == (other.period, other.mint, other.vote)
    }

    /// A share of an amount, rounded down in the payer's favor.
    pub(crate) fn share(amount: u64, rate: u32) -> u64 {
        let share = u128::from(amount) * u128::from(rate) / u128::from(Self::WHOLE);
        u64::try_from(share).expect("a rate is at most the whole")
    }

    /// Income tax due, rounded down within each bracket.
    pub(crate) fn income_due(&self, income: u64) -> u64 {
        let ends = self.income_tax.iter().skip(1).map(|&[from, _]| u64::from(from));
        self.income_tax
            .iter()
            .zip(ends.chain([u64::MAX]))
            .map(|(&[from, rate], end)| {
                Self::share(income.min(end).saturating_sub(from.into()), rate)
            })
            .sum()
    }
}
