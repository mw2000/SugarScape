/// One living agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Agent {
    /// Stable identity, never reused.
    pub id: u32,
    /// Row-major cell index.
    pub position: u32,
    /// Cells visible along each cardinal ray.
    pub vision: u32,
    /// Sugar needed per tick.
    pub metabolism: u32,
    /// Sugar held.
    pub wealth: u64,
}

/// Every movement of sugar during one tick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Flows {
    /// Land to agents. A transfer, not a source.
    pub harvested: u64,
    /// Sink: metabolized by agents.
    pub consumed: u64,
    /// Sink: estates of agents that died of age.
    pub expired: u64,
    /// Source: regrown on land.
    pub regenerated: u64,
    /// Sink: removed from land by the shock.
    pub destroyed: u64,
    /// Agents that died.
    pub deaths: u32,
}
