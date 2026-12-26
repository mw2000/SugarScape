use std::collections::{BTreeMap, BTreeSet};

use sugarscape_engine::{
    Action, Agent, Bank, Config, Credit, Firm, Flows, Intervention, Origin, Purpose, Simulation,
    Ties,
};

/// The rules of `ARCHITECTURE.md`, written for obviousness: coordinates, maps, and full scans.
#[derive(Debug)]
pub struct Oracle {
    pub(crate) config: Config,
    pub(crate) tick: u32,
    pub(crate) goods: Vec<usize>,
    pub(crate) treasury: u64,
    identities: u32,
    pub(crate) land: [Vec<u32>; 2],
    capacities: [Vec<u32>; 2],
    pub(crate) agents: BTreeMap<u32, Agent>,
    pub(crate) firms: Vec<Firm>,
    pub(crate) bank: Bank,
    pub(crate) prices: [u64; 2],
    /// Least wages of those who looked for work this tick, lowest first.
    pub(crate) seekers: Vec<u64>,
    /// Workers of each firm this tick.
    pub(crate) crews: Vec<u64>,
    /// Money founded or issued by the government, less money lost. Below zero once more is lost
    /// than that, because the bank creates money too.
    base: i128,
    /// What each acting agent decided this tick, by identity.
    pub(crate) actions: BTreeMap<u32, Action>,
}

impl Oracle {
    /// Check a new world, then follow it.
    #[must_use]
    pub fn found(simulation: &Simulation) -> Self {
        let config = simulation.config().clone();
        let agents: BTreeMap<_, _> = simulation.agents().iter().map(|&a| (a.id, a)).collect();
        assert!(agents.keys().copied().eq(0..config.agents), "founders are numbered from zero");
        let within = |value: u32, [low, high]: [u32; 2]| low <= value && value <= high;
        let endowment = u64::from(config.wealth);
        for agent in agents.values() {
            assert!(within(agent.vision, config.vision));
            assert!(within(agent.lifespan, config.lifespan));
            assert!(within(agent.metabolism[0], config.metabolism));
            assert!(within(agent.metabolism[1], config.spice.unwrap_or([0, 0])));
            let spice = if config.spice.is_some() { endowment } else { 0 };
            assert_eq!(agent.wealth, [endowment, spice]);
            assert_eq!(agent.origin, None);
            // The youngest are newborn, and the oldest die in the first tick.
            let oldest = if config.mixed_ages { i64::from(agent.lifespan) - 1 } else { 0 };
            assert!((-oldest..=0).contains(&i64::from(agent.born)), "an impossible first age");
            assert_eq!((agent.cash, agent.deposit, agent.income), (config.cash.into(), 0, 0));
        }
        let goods = if config.spice.is_some() { vec![0, 1] } else { vec![0] };
        let capacities = simulation.capacities().clone();
        for &good in &goods {
            let peak = capacities[good].iter().max();
            assert_eq!(peak, Some(&config.capacity), "a peak has full capacity");
        }
        assert_eq!(simulation.land(), &capacities, "land starts full");
        let (land, identities) = (capacities.clone(), config.agents);
        let bank =
            Bank { vault: config.credit.map_or(0, |credit| credit.reserve.into()), deficit: 0 };
        let mut firms = Vec::new();
        for owner in 0..config.industry.map_or(0, |industry| industry.firms) {
            let industry = config.industry.expect("firms belong to an industry");
            firms.push(Firm {
                owner: Some(owner),
                cash: industry.cash.into(),
                stock: 0,
                materials: 0,
                capital: industry.capital.into(),
                debt: 0,
                ask: 0,
                idle: 0,
            });
        }
        let base = agents.values().map(|agent| agent.cash).sum::<u64>()
            + firms.iter().map(|firm| firm.cash).sum::<u64>()
            + bank.vault;
        let oracle = Self {
            config,
            tick: 0,
            goods,
            treasury: 0,
            identities,
            land,
            capacities,
            agents,
            firms,
            bank,
            prices: [0; 2],
            seekers: Vec::new(),
            crews: Vec::new(),
            base: base.into(),
            actions: BTreeMap::new(),
        };
        oracle.compare(simulation);
        oracle
    }

    /// Advance one tick, taking only random draws from the engine, which has yet to step.
    pub fn step(&mut self, shock: u32, actions: &[Action], engine: &Simulation) -> Flows {
        self.actions = self.agents.keys().copied().zip(actions.iter().copied()).collect();
        let mut flows = Flows::default();
        self.renew(shock, &mut flows);
        let employed = match self.config.industry {
            Some(industry) if !self.agents.is_empty() => self.hire(industry, engine, &mut flows),
            _ => BTreeSet::new(),
        };
        self.migrate(&employed, engine);
        self.tick += 1;
        self.live(&employed, &mut flows);
        self.inherit_firms(engine);
        if self.config.trade > 0 {
            self.trade(engine, &mut flows);
        }
        if let Some(ages) = self.config.fertility {
            self.breed(ages, engine, &mut flows);
        }
        if let Some(market) = self.config.market {
            self.exchange(market, engine, &mut flows);
        }
        if let Some(industry) = self.config.industry
            && !self.agents.is_empty()
        {
            self.settle(industry, engine, &mut flows);
            self.launch(industry, engine, &mut flows);
        }
        if let Some(mut government) = self.config.government.clone()
            && self.tick.is_multiple_of(government.period)
        {
            if let Some(rate) = self.elect(&government) {
                government.income_tax = vec![[0, rate]];
                self.config.government = Some(government.clone());
            }
            self.govern(&government, &mut flows);
        }
        self.base += i128::from(flows.money.issued) - i128::from(flows.money.lost);
        flows
    }

    fn renew(&mut self, shock: u32, flows: &mut Flows) {
        for &good in &self.goods {
            for (units, &capacity) in self.land[good].iter_mut().zip(&self.capacities[good]) {
                let shocked = units.saturating_sub(shock);
                let regrown = (shocked + self.config.regrowth).min(capacity);
                flows.destroyed[good] += u64::from(*units - shocked);
                flows.regenerated[good] += u64::from(regrown - shocked);
                *units = regrown;
            }
        }
    }

    fn migrate(&mut self, employed: &BTreeSet<u32>, engine: &Simulation) {
        let occupied: BTreeSet<u32> = self.agents.values().map(|agent| agent.position).collect();
        let mut contests: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        for agent in self.agents.values().filter(|agent| !employed.contains(&agent.id)) {
            let path = self.actions.get(&agent.id).and_then(|action| action.path);
            let target = match path {
                Some(path) => {
                    let cell = self.follow(agent, path).expect("a path in sight");
                    assert!(path == 0 || !occupied.contains(&cell), "an illegal path");
                    cell
                }
                None => self.choose(agent, &occupied, engine),
            };
            if target != agent.position {
                contests.entry(target).or_default().push(agent.id);
            }
        }
        for (target, claimants) in contests {
            let winner =
                claimants.into_iter().max_by_key(|&id| (engine.draw(Purpose::Priority, id), id));
            let winner = winner.expect("a contest has claimants");
            self.agents.get_mut(&winner).expect("claimants are alive").position = target;
        }
    }

    /// Every path in an agent's sight, found by trying them all, with its cell and whether the
    /// agent may take it.
    #[must_use]
    pub fn paths(&self, agent: &Agent) -> BTreeMap<u32, (u32, bool)> {
        let occupied: BTreeSet<u32> = self.agents.values().map(|agent| agent.position).collect();
        (0..=4 * agent.vision + 4)
            .filter_map(|path| {
                let cell = self.follow(agent, path)?;
                Some((path, (cell, path == 0 || !occupied.contains(&cell))))
            })
            .collect()
    }

    /// Walk a path one cell at a time.
    fn follow(&self, agent: &Agent, path: u32) -> Option<u32> {
        let (width, height) = (self.config.width, self.config.height);
        if path == 0 {
            return Some(agent.position);
        }
        let (direction, distance) = ((path - 1) % 4, (path - 1) / 4 + 1);
        if distance > agent.vision {
            return None;
        }
        let (mut x, mut y) = (agent.position % width, agent.position / width);
        for _ in 0..distance {
            let (at, length) = if direction < 2 { (&mut x, width) } else { (&mut y, height) };
            let next = if direction % 2 == 0 { at.checked_sub(1) } else { Some(*at + 1) };
            *at = match next.filter(|&next| next < length) {
                Some(next) => next,
                None if !self.config.torus => return None,
                None if direction % 2 == 0 => length - 1,
                None => 0,
            };
            // Having come around, there is nothing further to see.
            if y * width + x == agent.position {
                return None;
            }
        }
        Some(y * width + x)
    }

    /// Take on a change that the engine accepted, and give the flows it causes.
    pub fn intervene(&mut self, intervention: &Intervention) -> Flows {
        let mut flows = Flows::default();
        let industry = self.config.industry.as_mut();
        match *intervention {
            Intervention::Policy(ref policy) => self.config.government = Some(policy.clone()),
            Intervention::Inheritance(inheritance) => self.config.inheritance = inheritance,
            Intervention::Regrowth(regrowth) => self.config.regrowth = regrowth,
            Intervention::Trade(trade) => self.config.trade = trade,
            Intervention::Productivity(productivity) => {
                industry.expect("an industry").productivity = productivity;
            }
            Intervention::Automation(automation) => {
                industry.expect("an industry").automation = automation;
            }
            Intervention::Entry(entrants) => industry.expect("an industry").entrants = entrants,
            Intervention::Lending { leverage, interest, collateral } => {
                self.config.credit = Some(Credit {
                    leverage,
                    interest,
                    collateral,
                    ..self.config.credit.expect("a bank")
                });
            }
            Intervention::Destruction(share) => {
                // Closed firms have nothing; open ones keep one unit.
                for firm in self.firms.iter_mut().filter(|firm| firm.capital >= 1) {
                    let lost = u128::from(firm.capital) * u128::from(share) / 10_000;
                    let lost = u64::try_from(lost).expect("a share").min(firm.capital - 1);
                    firm.capital -= lost;
                    flows.razed += lost;
                }
            }
        }
        flows
    }

    /// Harvest unless employed, eat, die, and inherit.
    fn live(&mut self, employed: &BTreeSet<u32>, flows: &mut Flows) {
        let mut dead = Vec::new();
        for (id, mut agent) in std::mem::take(&mut self.agents) {
            let mut starved = false;
            for &good in &self.goods {
                let found = &mut self.land[good][agent.position as usize];
                let harvest =
                    if employed.contains(&id) { 0 } else { u64::from(std::mem::take(found)) };
                let need = u64::from(agent.metabolism[good]);
                flows.harvested[good] += harvest;
                flows.consumed[good] += need.min(agent.wealth[good] + harvest);
                agent.wealth[good] = (agent.wealth[good] + harvest).saturating_sub(need);
                starved |= agent.wealth[good] == 0;
            }
            if starved || i64::from(self.tick) >= i64::from(agent.born) + i64::from(agent.lifespan)
            {
                flows.deaths += 1;
                dead.push(agent);
            } else {
                self.agents.insert(id, agent);
            }
        }
        for deceased in dead {
            let is_child =
                |a: &Agent| a.origin.is_some_and(|origin| origin.parents.contains(&deceased.id));
            let mut heirs: Vec<_> = self.agents.values_mut().filter(|a| is_child(a)).collect();
            let orphaned = heirs.is_empty() || !self.config.inheritance;
            // Deposits are paid out to the estate.
            flows.money.withdrawn += deceased.deposit;
            let mut cash = deceased.cash + deceased.deposit;
            match (&self.config.government, orphaned) {
                (None, true) => flows.money.lost += std::mem::take(&mut cash),
                (Some(_), true) => {
                    flows.money.escheated += cash;
                    self.treasury += std::mem::take(&mut cash);
                }
                (Some(government), false) => {
                    let tax = Self::percent(cash, government.estate_tax);
                    flows.money.estate_tax += tax;
                    self.treasury += tax;
                    cash -= tax;
                }
                (None, false) => {}
            }
            flows.money.inherited += cash;
            for unit in 0..usize::try_from(cash).expect("small worlds") {
                let heir = unit % heirs.len();
                heirs[heir].cash += 1;
            }
            for &good in &self.goods {
                let estate = deceased.wealth[good];
                if orphaned {
                    flows.expired[good] += estate;
                    continue;
                }
                // Hand out units one round at a time, eldest first.
                let rounds = usize::try_from(estate).expect("small worlds");
                for unit in 0..rounds {
                    let heir = unit % heirs.len();
                    heirs[heir].wealth[good] += 1;
                }
                flows.inherited[good] += estate;
            }
        }
    }

    fn trade(&mut self, engine: &Simulation, flows: &mut Flows) {
        let rank = |id: u32| (engine.draw(Purpose::Trade, id), id);
        let mut pairs = Vec::new();
        for a in self.agents.values() {
            for b in self.agents.values() {
                if rank(a.id) > rank(b.id) && self.adjacent(a.position, b.position) {
                    pairs.push((rank(a.id), rank(b.id)));
                }
            }
        }
        pairs.sort_unstable();
        for ((_, first), (_, second)) in pairs.into_iter().rev() {
            for _ in 0..self.config.trade {
                let (a, b) = (self.agents[&first], self.agents[&second]);
                let offers = [(a, b, 0), (b, a, 0), (a, b, 1), (b, a, 1)];
                let offer = offers.into_iter().find_map(|(buyer, seller, good)| {
                    Some((buyer, seller, good, Self::price(&buyer, &seller, good)?))
                });
                let Some((mut buyer, mut seller, good, price)) = offer else { break };
                let before = [Self::welfare(&buyer), Self::welfare(&seller)];
                buyer.wealth[good] += 1;
                buyer.wealth[1 - good] -= price;
                seller.wealth[good] -= 1;
                seller.wealth[1 - good] += price;
                let after = [Self::welfare(&buyer), Self::welfare(&seller)];
                assert!(after[0] > before[0] && after[1] > before[1], "a trade hurt someone");
                flows.deals += 1;
                flows.traded[good] += 1;
                flows.traded[1 - good] += price;
                self.agents.insert(buyer.id, buyer);
                self.agents.insert(seller.id, seller);
            }
        }
    }

    /// Try every price, keep those neither side would regret, and settle near the geometric mean.
    fn price(buyer: &Agent, seller: &Agent, good: usize) -> Option<u64> {
        let other = 1 - good;
        let acceptable = |price: &u64| {
            if seller.wealth[good] < 2 || buyer.wealth[other] <= *price {
                return false;
            }
            // Units of the other good that offset one unit of this one, as a fraction.
            let rate = |agent: &Agent, own: u64, paid: u64| {
                let [need, need_other] = [good, other].map(|g| u64::from(agent.metabolism[g]));
                (need * paid, need_other * own)
            };
            let bought = rate(buyer, buyer.wealth[good] + 1, buyer.wealth[other] - price);
            let sold = rate(seller, seller.wealth[good] - 1, seller.wealth[other] + price);
            bought.0 >= price * bought.1 && sold.0 <= price * sold.1
        };
        let prices: Vec<u64> = (1..buyer.wealth[other]).filter(acceptable).collect();
        let product = prices.first()? * prices.last()?;
        (1..=product).take_while(|mean| mean * mean <= product).last()
    }

    fn welfare(agent: &Agent) -> f64 {
        let part = |good: usize| {
            let held = u32::try_from(agent.wealth[good]).expect("small worlds");
            f64::from(agent.metabolism[good]) * f64::from(held).ln()
        };
        part(0) + part(1)
    }

    fn breed(&mut self, ages: [u32; 2], engine: &Simulation, flows: &mut Flows) {
        let rank = |id: u32| (engine.draw(Purpose::Mating, id), id);
        let mut suitors: Vec<_> = self.agents.keys().map(|&id| rank(id)).collect();
        suitors.sort_unstable();
        // Being too young, newborns never enter this set.
        let mut ready: BTreeSet<u32> = self
            .agents
            .values()
            .filter(|agent| {
                let age = i64::from(self.tick) - i64::from(agent.born);
                let rich = |&good: &usize| agent.wealth[good] > u64::from(self.config.wealth);
                i64::from(ages[0]) <= age
                    && age <= i64::from(ages[1])
                    && self.goods.iter().all(rich)
            })
            .map(|agent| agent.id)
            .collect();
        for (_, first) in suitors.into_iter().rev() {
            if !ready.contains(&first) {
                continue;
            }
            let home = self.agents[&first].position;
            let near = |&&id: &&u32| self.adjacent(home, self.agents[&id].position);
            let Some(second) = ready.iter().filter(near).copied().max_by_key(|&id| rank(id)) else {
                continue;
            };
            let other_home = self.agents[&second].position;
            let taken: BTreeSet<u32> = self.agents.values().map(|agent| agent.position).collect();
            let cells = self.config.width * self.config.height;
            let units = |cell: u32| {
                self.goods.iter().map(|&good| self.land[good][cell as usize]).sum::<u32>()
            };
            let cradle = (0..cells)
                .rev()
                .filter(|&cell| self.adjacent(home, cell) || self.adjacent(other_home, cell))
                .filter(|cell| !taken.contains(cell))
                .max_by_key(|&cell| match self.config.ties {
                    Ties::Random => (units(cell), engine.draw(Purpose::Cradle, cell)),
                    Ties::Index => (units(cell), 0),
                });
            let Some(position) = cradle else { continue };

            let couple = [self.agents[&first], self.agents[&second]];
            let bits = engine.draw(Purpose::Heredity, self.identities);
            let from = |bit: u32| couple[usize::from(bits & (1 << bit) != 0)];
            let mut child = Agent {
                id: self.identities,
                position,
                vision: from(0).vision,
                metabolism: [from(1).metabolism[0], from(2).metabolism[1]],
                born: i32::try_from(self.tick).expect("a short history"),
                lifespan: from(3).lifespan,
                wealth: [0, 0],
                cash: 0,
                deposit: 0,
                income: 0,
                origin: Some(Origin {
                    parents: [first, second],
                    wealth: couple[0].wealth[0]
                        + couple[0].wealth[1]
                        + couple[1].wealth[0]
                        + couple[1].wealth[1],
                }),
            };
            for &good in &self.goods {
                let cost = u64::from(self.config.wealth);
                let half = cost / 2;
                self.agents.get_mut(&first).expect("alive").wealth[good] -= cost - half;
                self.agents.get_mut(&second).expect("alive").wealth[good] -= half;
                child.wealth[good] = cost;
                flows.endowed[good] += cost;
            }
            ready.remove(&first);
            ready.remove(&second);
            self.agents.insert(child.id, child);
            self.identities += 1;
            flows.births += 1;
        }
    }

    /// Require the engine to be in the same state.
    pub fn compare(&self, simulation: &Simulation) {
        assert_eq!(simulation.tick(), self.tick);
        assert_eq!(simulation.treasury(), self.treasury, "treasury after {}", self.tick);
        assert_eq!(simulation.land(), &self.land, "land after tick {}", self.tick);
        assert_eq!(simulation.firms(), self.firms, "firms after tick {}", self.tick);
        assert_eq!(simulation.bank(), self.bank, "bank after tick {}", self.tick);
        assert_eq!(simulation.prices(), self.prices, "prices after tick {}", self.tick);
        assert_eq!(simulation.config(), &self.config, "policy after tick {}", self.tick);
        let money = self.agents.values().map(|agent| agent.cash + agent.deposit).sum::<u64>()
            + self.firms.iter().map(|firm| firm.cash).sum::<u64>()
            + self.treasury
            + self.bank.vault;
        let owed = self.firms.iter().map(|firm| firm.debt).sum::<u64>() + self.bank.deficit;
        assert_eq!(
            i128::from(money),
            self.base + i128::from(owed),
            "unbacked money after tick {}",
            self.tick
        );
        let agents: Vec<_> = self.agents.values().copied().collect();
        assert_eq!(simulation.agents(), agents, "agents after tick {}", self.tick);
        let cells: BTreeSet<_> = agents.iter().map(|agent| agent.position).collect();
        assert_eq!(cells.len(), agents.len(), "two agents share a cell");
    }

    /// Scan the whole map for cells in sight and rank them.
    pub(crate) fn choose(
        &self,
        agent: &Agent,
        occupied: &BTreeSet<u32>,
        engine: &Simulation,
    ) -> u32 {
        let width = self.config.width;
        let (x, y) = (agent.position % width, agent.position / width);
        // With two goods, a unit counts by the agent's marginal rate of substitution.
        let value = |site: u32| {
            let [sugar, spice] = self.goods.iter().fold([0; 2], |mut found: [u64; 2], &good| {
                found[good] = self.land[good][site as usize].into();
                found
            });
            if self.goods.len() == 1 {
                return sugar;
            }
            sugar * u64::from(agent.metabolism[0]) * agent.wealth[1]
                + spice * u64::from(agent.metabolism[1]) * agent.wealth[0]
        };
        let mut ranked: Vec<_> = (0..self.config.height)
            .flat_map(|row| (0..width).map(move |column| (column, row)))
            .filter_map(|(column, row)| {
                let site = row * width + column;
                let distance = if row == y {
                    self.gap(x, column, width)
                } else if column == x {
                    self.gap(y, row, self.config.height)
                } else {
                    return None;
                };
                let free = site == agent.position || !occupied.contains(&site);
                let seen = distance <= agent.vision && free;
                let turn = self.turn(agent, [column, row], distance, engine);
                seen.then(|| (u64::MAX - value(site), distance, turn, site))
            })
            .collect();
        ranked.sort_unstable();
        ranked[0].3
    }

    /// The best lot among the directions in which an agent sees a cell at this distance: west,
    /// east, north, and south have two bytes of its draw each, and the lowest goes first.
    fn turn(&self, agent: &Agent, cell: [u32; 2], distance: u32, engine: &Simulation) -> [u16; 2] {
        if self.config.ties == Ties::Index || distance == 0 {
            return [0; 2];
        }
        let sides = [self.config.width, self.config.height];
        let home = [agent.position % sides[0], agent.position / sides[0]];
        let bytes = engine.draw(Purpose::Direction, agent.id).to_le_bytes();
        let mut best = [u16::MAX; 2];
        for direction in 0..4_u16 {
            let axis = usize::from(direction / 2);
            let (from, to) = if direction % 2 == 0 {
                (cell[axis], home[axis])
            } else {
                (home[axis], cell[axis])
            };
            let ahead = (to + sides[axis] - from) % sides[axis];
            let is_reached = from <= to || self.config.torus;
            if cell[1 - axis] == home[1 - axis] && ahead == distance && is_reached {
                let at = 2 * usize::from(direction);
                best = best.min([u16::from_le_bytes([bytes[at], bytes[at + 1]]), direction]);
            }
        }
        best
    }

    /// Whether two cells touch along an edge.
    fn adjacent(&self, a: u32, b: u32) -> bool {
        let width = self.config.width;
        let across = self.gap(a % width, b % width, width);
        let down = self.gap(a / width, b / width, self.config.height);
        across + down == 1
    }

    /// Shortest way between two coordinates of an axis.
    fn gap(&self, from: u32, to: u32, length: u32) -> u32 {
        let direct = from.abs_diff(to);
        if self.config.torus { direct.min(length - direct) } else { direct }
    }
}
