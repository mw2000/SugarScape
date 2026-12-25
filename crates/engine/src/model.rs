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

/// Every movement of goods during one tick.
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
    /// Exchanges agreed.
    pub deals: u64,
    /// Agents born.
    pub births: u32,
    /// Agents that died.
    pub deaths: u32,
}
