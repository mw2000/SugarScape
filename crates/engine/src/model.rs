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
    /// Completed ticks at birth. Zero for founders.
    pub born: u32,
    /// Age at which the agent dies.
    pub lifespan: u32,
    /// Goods held.
    pub wealth: Basket,
    /// Money held.
    pub cash: u64,
    /// Sales revenue since the last assessment. Zero in a world without a government.
    pub income: u64,
    /// Family the agent was born into. Founders have none.
    pub origin: Option<Origin>,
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
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Money {
    /// Buyers to the treasury.
    pub sales_tax: u64,
    /// Agents to the treasury, on their sales.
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
}

/// Every movement of goods and money during one tick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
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
    /// Between agents at auction, against money. A transfer.
    pub sold: Basket,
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
}
