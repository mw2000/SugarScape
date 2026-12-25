use tracing::instrument;

use crate::terrain::Terrain;
use crate::{Agent, Config, Error, Landscape, Simulation};

const MAGIC: &[u8; 4] = b"SGRS";
/// Bump when the layout or the transition changes: old snapshots would continue differently.
const VERSION: u32 = 1;
/// Magic, version, thirteen `u32` settings, the seed, tick, and population.
const HEADER_BYTES: u64 = 4 + 4 + 13 * 4 + 8 + 4 + 4;
const SITE_BYTES: u64 = 4;
const AGENT_BYTES: u64 = 4 * 4 + 8;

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
        let config = reader.config()?;
        config.validate()?;
        let (tick, population) = (reader.u32()?, reader.u32()?);
        let expected = HEADER_BYTES
            + SITE_BYTES * u64::from(config.cells())
            + AGENT_BYTES * u64::from(population);
        if body.len() as u64 != expected {
            return Err(Error::Snapshot("length does not match its header"));
        }
        if population > 0 && tick >= config.lifespan {
            return Err(Error::Snapshot("agents outlived their lifespan"));
        }

        let capacities = Terrain::capacities(&config);
        let mut sugar = Vec::with_capacity(capacities.len());
        for &capacity in &capacities {
            let held = reader.u32()?;
            if held > capacity {
                return Err(Error::Snapshot("sugar exceeds a cell's capacity"));
            }
            sugar.push(held);
        }
        let mut occupied = vec![false; sugar.len()];
        let mut agents: Vec<Agent> = Vec::with_capacity(population as usize);
        for _ in 0..population {
            let agent = reader.agent()?;
            Self::check(&config, tick, agent, agents.last())?;
            if std::mem::replace(&mut occupied[agent.position as usize], true) {
                return Err(Error::Snapshot("two agents share a cell"));
            }
            agents.push(agent);
        }
        assert!(reader.0.is_empty(), "the length check covers every byte");
        Ok(Self::assemble(config, tick, sugar, capacities, agents))
    }

    fn check(
        config: &Config,
        tick: u32,
        agent: Agent,
        previous: Option<&Agent>,
    ) -> Result<(), Error> {
        let within = |value, [low, high]: [u32; 2]| (low..=high).contains(&value);
        let richest = u64::from(config.wealth) + u64::from(config.capacity) * u64::from(tick);
        let checks = [
            (agent.id < config.agents, "unknown identity"),
            (previous.is_none_or(|p| p.id < agent.id), "identities are not sorted and unique"),
            (agent.position < config.cells(), "an agent is off the map"),
            (within(agent.vision, config.vision), "vision outside its range"),
            (within(agent.metabolism, config.metabolism), "metabolism outside its range"),
            ((1..=richest).contains(&agent.wealth), "unattainable wealth"),
        ];
        match checks.iter().find(|(holds, _)| !holds) {
            Some((_, broken)) => Err(Error::Snapshot(broken)),
            None => Ok(()),
        }
    }

    fn encode(&self) -> Vec<u8> {
        let population = u32::try_from(self.agents.len()).expect("population fits u32");
        let length = HEADER_BYTES
            + SITE_BYTES * self.sugar.len() as u64
            + AGENT_BYTES * u64::from(population);
        let length = usize::try_from(length).expect("a snapshot fits in memory");
        let mut bytes = Vec::with_capacity(length + blake3::OUT_LEN);
        let config = &self.config;
        let settings = [
            VERSION,
            config.width,
            config.height,
            config.agents,
            config.capacity,
            config.regrowth,
            config.lifespan,
            config.wealth,
            config.vision[0],
            config.vision[1],
            config.metabolism[0],
            config.metabolism[1],
            u32::from(config.torus),
            u32::from(config.landscape == Landscape::Scattered),
        ];
        bytes.extend_from_slice(MAGIC);
        for value in settings {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        bytes.extend_from_slice(&config.seed.to_le_bytes());
        bytes.extend_from_slice(&self.tick.to_le_bytes());
        bytes.extend_from_slice(&population.to_le_bytes());
        for value in &self.sugar {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        for agent in &self.agents {
            for value in [agent.id, agent.position, agent.vision, agent.metabolism] {
                bytes.extend_from_slice(&value.to_le_bytes());
            }
            bytes.extend_from_slice(&agent.wealth.to_le_bytes());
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

    fn config(&mut self) -> Result<Config, Error> {
        Ok(Config {
            width: self.u32()?,
            height: self.u32()?,
            agents: self.u32()?,
            capacity: self.u32()?,
            regrowth: self.u32()?,
            lifespan: self.u32()?,
            wealth: self.u32()?,
            vision: [self.u32()?, self.u32()?],
            metabolism: [self.u32()?, self.u32()?],
            torus: self.flag()?,
            landscape: if self.flag()? { Landscape::Scattered } else { Landscape::Peaks },
            seed: self.u64()?,
        })
    }

    fn agent(&mut self) -> Result<Agent, Error> {
        Ok(Agent {
            id: self.u32()?,
            position: self.u32()?,
            vision: self.u32()?,
            metabolism: self.u32()?,
            wealth: self.u64()?,
        })
    }
}
