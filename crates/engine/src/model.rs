use serde::{Deserialize, Serialize};

/// Quantities of sugar, then spice.
pub type Basket = [u64; 2];

/// One living agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Agent {
    /// Stable identity, never reused. Later births have larger identities.
    pub id: u32,
    /// Row-major cell index.
    pub position: u32,
    /// Cells visible along each cardinal ray.
    pub vision: u32,
    /// Sugar and spice needed per tick. Spice is zero in a world without it.
    pub metabolism: [u32; 2],
    /// Completed ticks at birth. Zero or less for founders, who can start older.
    pub born: i32,
    /// Age at which the agent dies.
    pub lifespan: u32,
    /// Goods held.
    pub wealth: Basket,
    /// Money held.
    pub cash: u64,
    /// Money kept at the bank, which owes it back. Zero in a world where nobody saves.
    pub deposit: u64,
    /// Sales revenue, wages, dividends, and payments from the bank since the last assessment. Zero in a world without a government.
    pub income: u64,
    /// Family the agent was born into. Founders have none.
    pub origin: Option<Origin>,
}

impl Agent {
    /// Cash and deposits together.
    #[must_use]
    pub fn money(&self) -> u64 {
        self.cash + self.deposit
    }

    /// Ticks lived after some completed ticks of the world.
    ///
    /// # Panics
    ///
    /// Panics if the agent was not yet born.
    #[must_use]
    pub fn age(&self, tick: u32) -> u32 {
        let age = i64::from(tick) - i64::from(self.born);
        u32::try_from(age).expect("the living were born and never outlive u32")
    }
}

/// Circumstances of a birth.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Origin {
    /// Identities of the parents, the one who proposed first.
    pub parents: [u32; 2],
    /// Units of all goods the parents held just before paying for the child.
    pub wealth: u64,
}

/// Every movement of money during one tick, apart from revenue in `Flows`.
///
/// Banks create money by lending and destroy it when they are repaid or cover a loss.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Money {
    /// Buyers to the treasury.
    pub sales_tax: u64,
    /// Agents to the treasury, on their income.
    pub income_tax: u64,
    /// Agents to the treasury, on their cash.
    pub wealth_tax: u64,
    /// Estates with heirs to the treasury.
    pub estate_tax: u64,
    /// Estates without heirs to the treasury.
    pub escheated: u64,
    /// The dead to their children.
    pub inherited: u64,
    /// The treasury to agents.
    pub transferred: u64,
    /// Source: created for the treasury.
    pub issued: u64,
    /// Sink: estates without heirs where there is no treasury.
    pub lost: u64,
    /// Income tax due from agents who had already spent the money. Forgiven, not moved.
    pub uncollected: u64,
    /// Transfers promised but not funded. Not moved.
    pub shortfall: u64,
    /// Firms to workers.
    pub wages: u64,
    /// Buyers to firms: the part of revenue that is not between agents.
    pub takings: u64,
    /// Firms to their owners.
    pub dividends: u64,
    /// Firms to agents, for materials: the part of revenue that is not between agents or firms.
    pub purchases: u64,
    /// Founders to their new firms.
    pub staked: u64,
    /// Closing firms to their owners.
    pub refunded: u64,
    /// Firms to the bank.
    pub interest: u64,
    /// The bank to everyone.
    pub distributed: u64,
    /// Source: created for firms, against debt.
    pub lent: u64,
    /// Sink: firms' debt paid off.
    pub repaid: u64,
    /// Sink: the bank's own money, against losses.
    pub covered: u64,
    /// Debt written off. Not moved: the money stays where it was spent.
    pub defaulted: u64,
    /// Agents' cash into their deposits.
    pub deposited: u64,
    /// Deposits back into cash, for spending, taxes, stakes, or the estates of the dead.
    pub withdrawn: u64,
    /// The vault to deposits, as interest on them.
    pub deposit_interest: u64,
    /// Interest owed on deposits that the vault could not pay. Forgiven, not moved.
    pub unpaid: u64,
}

/// Every movement of goods and money during one tick.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Flows {
    /// Land to agents. A transfer, not a source.
    pub harvested: Basket,
    /// Sink: metabolized by agents.
    pub consumed: Basket,
    /// Sink: estates nobody inherited.
    pub expired: Basket,
    /// Source: regrown on land.
    pub regenerated: Basket,
    /// Sink: removed from land by the shock.
    pub destroyed: Basket,
    /// The dead to their children. A transfer.
    pub inherited: Basket,
    /// Between neighbors, against the other good. A transfer.
    pub traded: Basket,
    /// Parents to newborns. A transfer.
    pub endowed: Basket,
    /// Between agents, or from firms to agents, at auction against money. A transfer.
    pub sold: Basket,
    /// Source: made by firms.
    pub produced: Basket,
    /// Firms to agents: a part of `sold`.
    pub supplied: Basket,
    /// Goods turned into capital.
    pub invested: Basket,
    /// Founders' goods turned into the capital of new firms.
    pub staked: Basket,
    /// Closing firms' goods to their owners. A transfer.
    pub refunded: Basket,
    /// Agents to firms, as materials: a part of `sold`.
    pub delivered: Basket,
    /// Firms to firms, as materials: a part of `sold`.
    pub wholesale: Basket,
    /// Sink: materials used up in production.
    pub used: Basket,
    /// Closing firms' materials to their owners. A transfer.
    pub returned: Basket,
    /// Sink: capital worn out.
    pub worn: u64,
    /// Sink: capital of closing firms.
    pub scrapped: u64,
    /// Sink: capital destroyed by an intervention between ticks.
    #[serde(default)]
    pub razed: u64,
    /// Money buyers paid sellers for each good, before tax. A transfer.
    pub revenue: Basket,
    /// Public accounts and estates.
    pub money: Money,
    /// Barter exchanges agreed.
    pub deals: u64,
    /// Agents born.
    pub births: u32,
    /// Agents that died.
    pub deaths: u32,
    /// Agents that worked for a firm.
    pub employed: u32,
    /// Firms that could not pay interest, or closed in debt.
    pub bankruptcies: u32,
    /// Firms founded.
    pub founded: u32,
    /// Firms closed by their owners.
    pub closed: u32,
}
