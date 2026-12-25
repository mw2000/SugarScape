use tracing::instrument;

use crate::terrain::Terrain;
use crate::{Agent, Auction, Config, Error, Government, Landscape, Market, Origin, Simulation};

const MAGIC: &[u8; 4] = b"SGRS";
/// Bump when the layout or the transition changes: old snapshots would continue differently.
const VERSION: u32 = 3;
/// Number of `u32` settings. Income tax brackets always take their greatest number of slots.
const SETTINGS: usize = 32 + 2 * Government::BRACKETS_MAX;
/// Magic, version, settings, the seed, tick, identities, population, and treasury.
const HEADER_BYTES: u64 = 4 + 4 + SETTINGS as u64 * 4 + 8 + 3 * 4 + 8;
/// One good on one cell.
const SITE_BYTES: u64 = 4;
/// Nine `u32` fields, two holdings, cash, income, and the wealth of the parents.
const AGENT_BYTES: u64 = 9 * 4 + 5 * 8;
/// Parent of a founder.
const NOBODY: u32 = u32::MAX;

impl Simulation {
    /// Version of the transition and of the snapshot layout.
    pub const VERSION: u32 = VERSION;

    /// Canonical bytes of this state, sealed with their BLAKE3 hash.
    #[must_use]
    #[instrument(level = "debug", skip(self), fields(tick = self.tick))]
    pub fn snapshot(&self) -> Vec<u8> {
        let mut bytes = self.encode();
        let hash = blake3::hash(&bytes);
        bytes.extend_from_slice(hash.as_bytes());
        bytes
    }

    /// Hash that identifies this state: equal states, and only those, share it.
    #[must_use]
    #[instrument(level = "debug", skip(self), fields(tick = self.tick))]
    pub fn fingerprint(&self) -> String {
        blake3::hash(&self.encode()).to_hex().to_string()
    }

    /// Resume a state from its canonical bytes.
    ///
    /// # Errors
    ///
    /// Refuses bytes that are damaged, from another version, or not a possible state.
    #[instrument(level = "debug", skip(bytes), fields(bytes = bytes.len()))]
    pub fn restore(bytes: &[u8]) -> Result<Self, Error> {
        let (body, seal) =
            bytes.split_last_chunk::<{ blake3::OUT_LEN }>().ok_or(Error::Snapshot("truncated"))?;
        if blake3::hash(body) != *seal {
            return Err(Error::Snapshot("checksum mismatch"));
        }
        let mut reader = Reader(body);
        if reader.take::<4>()? != *MAGIC {
            return Err(Error::Snapshot("not a snapshot"));
        }
        if reader.u32()? != VERSION {
            return Err(Error::Snapshot("unsupported version"));
        }
        let encoded = reader.0;
        let config = reader.config()?;
        config.validate()?;
        // Absent institutions and unused brackets have exactly one encoding.
        if !encoded.starts_with(Self::settings(&config).map(u32::to_le_bytes).as_flattened()) {
            return Err(Error::Snapshot("settings are not canonical"));
        }
        let (tick, identities, population) = (reader.u32()?, reader.u32()?, reader.u32()?);
        let treasury = reader.u64()?;
        let expected = HEADER_BYTES
            + SITE_BYTES * u64::from(config.cells()) * config.goods() as u64
            + AGENT_BYTES * u64::from(population);
        if body.len() as u64 != expected {
            return Err(Error::Snapshot("length does not match its header"));
        }
        if tick > Config::TICKS_MAX {
            return Err(Error::Snapshot("the tick is past the last one"));
        }
        // Two parents have at most one child a tick.
        let born = identities.checked_sub(config.agents).map(u64::from);
        let most = config.fertility.map_or(0, |_| u64::from(tick) * u64::from(config.cells() / 2));
        if born.is_none_or(|born| born > most) {
            return Err(Error::Snapshot("impossible number of identities"));
        }

        let capacities = Terrain::capacities(&config);
        let mut land = [Vec::new(), Vec::new()];
        for (land, capacities) in land.iter_mut().zip(&capacities) {
            land.reserve_exact(capacities.len());
            for &capacity in capacities {
                let held = reader.u32()?;
                if held > capacity {
                    return Err(Error::Snapshot("a cell exceeds its capacity"));
                }
                land.push(held);
            }
        }
        let mut occupied = vec![false; land[0].len()];
        let mut agents: Vec<Agent> = Vec::with_capacity(population as usize);
        for _ in 0..population {
            let agent = reader.agent()?;
            Self::check(&config, tick, identities, &agent, agents.last())?;
            if std::mem::replace(&mut occupied[agent.position as usize], true) {
                return Err(Error::Snapshot("two agents share a cell"));
            }
            agents.push(agent);
        }
        assert!(reader.0.is_empty(), "the length check covers every byte");
        for good in 0..config.goods() {
            // Everything in the world was endowed, lay on the land at first, or has regrown.
            let grown: u64 = capacities[good].iter().map(|&capacity| u64::from(capacity)).sum();
            let source = u128::from(config.agents) * u128::from(config.wealth)
                + u128::from(grown) * (u128::from(tick) + 1);
            let held: u128 = agents.iter().map(|agent| u128::from(agent.wealth[good])).sum();
            let lying: u128 = land[good].iter().map(|&units| u128::from(units)).sum();
            if held + lying > source {
                return Err(Error::Snapshot("more goods than ever existed"));
            }
        }
        // An assessment clears incomes, and each auction pays at most all money for one unit.
        let money = config.money(tick);
        let assessed = config.government.as_ref().map_or(0, |g| u64::from(tick % g.period));
        let auctions = config.market.map_or(0, |m| u64::from(m.rounds) * config.goods() as u64);
        let earned = money * assessed * auctions;
        let cash: u128 = agents.iter().map(|agent| u128::from(agent.cash)).sum();
        if cash + u128::from(treasury) > money.into() {
            return Err(Error::Snapshot("more money than ever existed"));
        }
        if treasury > 0 && config.government.is_none() {
            return Err(Error::Snapshot("a treasury without a government"));
        }
        if agents.iter().any(|agent| agent.income > earned) {
            return Err(Error::Snapshot("impossible income"));
        }
        Ok(Self::assemble(config, tick, identities, treasury, land, capacities, agents))
    }

    fn check(
        config: &Config,
        tick: u32,
        identities: u32,
        agent: &Agent,
        previous: Option<&Agent>,
    ) -> Result<(), Error> {
        let within = |value, [low, high]: [u32; 2]| (low..=high).contains(&value);
        let family = match agent.origin {
            None => agent.id < config.agents && agent.born == 0,
            Some(Origin { parents: [a, b], .. }) => {
                agent.id >= config.agents && agent.born > 0 && a != b && a.max(b) < agent.id
            }
        };
        let spice = match config.spice {
            None => agent.metabolism[1] == 0 && agent.wealth[1] == 0,
            Some(range) => within(agent.metabolism[1], range) && agent.wealth[1] > 0,
        };
        let checks = [
            (agent.id < identities, "unknown identity"),
            (previous.is_none_or(|p| p.id < agent.id), "identities are not sorted and unique"),
            (previous.is_none_or(|p| p.born <= agent.born), "births are out of order"),
            (family, "impossible origin"),
            (agent.position < config.cells(), "an agent is off the map"),
            (within(agent.vision, config.vision), "vision outside its range"),
            (within(agent.metabolism[0], config.metabolism), "metabolism outside its range"),
            (within(agent.lifespan, config.lifespan), "lifespan outside its range"),
            (
                tick.checked_sub(agent.born).is_some_and(|age| age < agent.lifespan),
                "impossible age",
            ),
            (agent.wealth[0] > 0, "a starved agent is alive"),
            (spice, "impossible spice"),
        ];
        match checks.iter().find(|(holds, _)| !holds) {
            Some((_, broken)) => Err(Error::Snapshot(broken)),
            None => Ok(()),
        }
    }

    /// Everything in the configuration except the seed. Zeros stand for what is absent, because
    /// no valid range, number of rounds, period, or eligibility limit is zero.
    fn settings(config: &Config) -> [u32; SETTINGS] {
        let [spice, fertility] = [config.spice, config.fertility].map(Option::unwrap_or_default);
        let market = config.market.map_or([0; 3], |market| {
            [market.rounds, u32::from(market.auction == Auction::Discriminatory), market.thrift]
        });
        let mut settings = [0; SETTINGS];
        let mut slots = settings.iter_mut();
        let mut put = |values: &[u32]| {
            for &value in values {
                *slots.next().expect("a slot for every setting") = value;
            }
        };
        put(&[config.width, config.height, config.agents, config.capacity, config.regrowth]);
        put(&config.lifespan);
        put(&[config.wealth]);
        put(&config.vision);
        put(&config.metabolism);
        put(&spice);
        put(&[config.trade]);
        put(&fertility);
        put(&[u32::from(config.inheritance), config.cash]);
        put(&market);
        let government = config.government.as_ref();
        put(&government.map_or([0; 8], |government| {
            [
                government.period,
                government.sales_tax,
                government.wealth_tax,
                government.estate_tax,
                government.transfer,
                government.below.unwrap_or(0),
                government.mint,
                u32::try_from(government.income_tax.len()).expect("few brackets"),
            ]
        }));
        let brackets = government.map_or(&[][..], |government| &government.income_tax);
        for slot in 0..Government::BRACKETS_MAX {
            put(brackets.get(slot).unwrap_or(&[0; 2]));
        }
        put(&[u32::from(config.torus), u32::from(config.landscape == Landscape::Scattered)]);
        assert!(slots.next().is_none(), "every slot is used");
        settings
    }

    fn encode(&self) -> Vec<u8> {
        let population = u32::try_from(self.agents.len()).expect("population fits u32");
        let length = HEADER_BYTES
            + SITE_BYTES * self.land.iter().map(|land| land.len() as u64).sum::<u64>()
            + AGENT_BYTES * u64::from(population);
        let length = usize::try_from(length).expect("a snapshot fits in memory");
        let mut bytes = Vec::with_capacity(length + blake3::OUT_LEN);
        bytes.extend_from_slice(MAGIC);
        bytes.extend_from_slice(&VERSION.to_le_bytes());
        for value in Self::settings(&self.config) {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        bytes.extend_from_slice(&self.config.seed.to_le_bytes());
        bytes.extend_from_slice(&self.tick.to_le_bytes());
        bytes.extend_from_slice(&self.identities.to_le_bytes());
        bytes.extend_from_slice(&population.to_le_bytes());
        bytes.extend_from_slice(&self.treasury.to_le_bytes());
        for value in self.land.iter().flatten() {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        for agent in &self.agents {
            let Origin { parents, wealth } =
                agent.origin.unwrap_or(Origin { parents: [NOBODY; 2], wealth: 0 });
            for value in [
                agent.id,
                agent.position,
                agent.vision,
                agent.metabolism[0],
                agent.metabolism[1],
                agent.born,
                agent.lifespan,
                parents[0],
                parents[1],
            ] {
                bytes.extend_from_slice(&value.to_le_bytes());
            }
            for value in [agent.wealth[0], agent.wealth[1], agent.cash, agent.income, wealth] {
                bytes.extend_from_slice(&value.to_le_bytes());
            }
        }
        assert_eq!(bytes.len(), length, "the layout constants match the encoder");
        bytes
    }
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N], Error> {
        let (head, tail) = self.0.split_first_chunk().ok_or(Error::Snapshot("truncated"))?;
        self.0 = tail;
        Ok(*head)
    }

    fn u32(&mut self) -> Result<u32, Error> {
        self.take().map(u32::from_le_bytes)
    }

    fn u64(&mut self) -> Result<u64, Error> {
        self.take().map(u64::from_le_bytes)
    }

    fn flag(&mut self) -> Result<bool, Error> {
        match self.u32()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(Error::Snapshot("a flag is neither zero nor one")),
        }
    }

    fn range(&mut self) -> Result<[u32; 2], Error> {
        Ok([self.u32()?, self.u32()?])
    }

    fn optional_range(&mut self) -> Result<Option<[u32; 2]>, Error> {
        self.range().map(|range| (range != [0; 2]).then_some(range))
    }

    fn market(&mut self) -> Result<Option<Market>, Error> {
        let (rounds, discriminatory, thrift) = (self.u32()?, self.flag()?, self.u32()?);
        let auction = if discriminatory { Auction::Discriminatory } else { Auction::Uniform };
        Ok((rounds > 0).then_some(Market { rounds, auction, thrift }))
    }

    fn government(&mut self) -> Result<Option<Government>, Error> {
        let period = self.u32()?;
        let [sales_tax, wealth_tax, estate_tax] = [self.u32()?, self.u32()?, self.u32()?];
        let (transfer, below, mint) = (self.u32()?, self.u32()?, self.u32()?);
        let brackets = self.u32()? as usize;
        let mut income_tax = Vec::with_capacity(Government::BRACKETS_MAX);
        for _ in 0..Government::BRACKETS_MAX {
            income_tax.push(self.range()?);
        }
        income_tax.truncate(brackets);
        let below = (below > 0).then_some(below);
        Ok((period > 0).then_some(Government {
            period,
            sales_tax,
            income_tax,
            wealth_tax,
            estate_tax,
            transfer,
            below,
            mint,
        }))
    }

    fn config(&mut self) -> Result<Config, Error> {
        Ok(Config {
            width: self.u32()?,
            height: self.u32()?,
            agents: self.u32()?,
            capacity: self.u32()?,
            regrowth: self.u32()?,
            lifespan: self.range()?,
            wealth: self.u32()?,
            vision: self.range()?,
            metabolism: self.range()?,
            spice: self.optional_range()?,
            trade: self.u32()?,
            fertility: self.optional_range()?,
            inheritance: self.flag()?,
            cash: self.u32()?,
            market: self.market()?,
            government: self.government()?,
            torus: self.flag()?,
            landscape: if self.flag()? { Landscape::Scattered } else { Landscape::Peaks },
            seed: self.u64()?,
        })
    }

    fn agent(&mut self) -> Result<Agent, Error> {
        let (id, position, vision) = (self.u32()?, self.u32()?, self.u32()?);
        let metabolism = self.range()?;
        let (born, lifespan, parents) = (self.u32()?, self.u32()?, self.range()?);
        let wealth = [self.u64()?, self.u64()?];
        let (cash, income, inherited) = (self.u64()?, self.u64()?, self.u64()?);
        let origin = match (parents, inherited) {
            ([NOBODY, NOBODY], 0) => None,
            _ => Some(Origin { parents, wealth: inherited }),
        };
        Ok(Agent { id, position, vision, metabolism, born, lifespan, wealth, cash, income, origin })
    }
}
