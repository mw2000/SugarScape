use std::cmp::Reverse;

use tracing::instrument;

use crate::draws::Purpose;
use crate::simulation::VACANT;
use crate::{Agent, Basket, Flows, Government, Money, Origin, Simulation, Ties};

/// What a dead agent leaves until its heirs are paid.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Estate {
    id: u32,
    wealth: Basket,
    cash: u64,
    heirs: u32,
    paid: u32,
}

impl Estate {
    pub(crate) fn of(agent: &Agent) -> Self {
        Self { id: agent.id, wealth: agent.wealth, cash: agent.cash, heirs: 0, paid: 0 }
    }

    /// The estate each parent of an agent left this tick, if any.
    fn left_to(agent: &Agent, estates: &[Self]) -> [Option<usize>; 2] {
        agent.origin.map_or([None; 2], |origin| {
            origin
                .parents
                .map(|parent| estates.binary_search_by_key(&parent, |estate| estate.id).ok())
        })
    }
}

impl Money {
    /// Cash without an heir falls to the treasury, or is lost where there is none.
    pub(crate) fn abandon(&mut self, cash: u64, has_treasury: bool) {
        if has_treasury {
            self.escheated += cash;
        } else {
            self.lost += cash;
        }
    }
}

impl Simulation {
    /// Tax cash that has heirs, then split estates equally among living children. Leftover units
    /// go to the eldest, one each.
    #[instrument(level = "trace", skip_all)]
    pub(crate) fn bequeath(&mut self, flows: &mut Flows) {
        let Self { config, agents, estates, .. } = self;
        let rate = config.government.as_ref().map_or(0, |government| government.estate_tax);
        for agent in agents.iter() {
            for index in Estate::left_to(agent, estates).into_iter().flatten() {
                estates[index].heirs += 1;
            }
        }
        for estate in estates.iter_mut().filter(|estate| estate.heirs > 0) {
            let tax = Government::share(estate.cash, rate);
            estate.cash -= tax;
            flows.money.estate_tax += tax;
        }
        for agent in agents.iter_mut() {
            for index in Estate::left_to(agent, estates).into_iter().flatten() {
                let Estate { wealth, cash, heirs, paid, .. } = &mut estates[index];
                let heirs = u64::from(*heirs);
                let part = |whole: u64| whole / heirs + u64::from(u64::from(*paid) < whole % heirs);
                for good in 0..2 {
                    let share = part(wealth[good]);
                    agent.wealth[good] += share;
                    flows.inherited[good] += share;
                }
                let share = part(*cash);
                agent.cash += share;
                flows.money.inherited += share;
                *paid += 1;
            }
        }
        for estate in estates.drain(..) {
            assert_eq!(estate.paid, estate.heirs, "every heir is paid once");
            if estate.heirs == 0 {
                flows.money.abandon(estate.cash, config.government.is_some());
                for good in 0..2 {
                    flows.expired[good] += estate.wealth[good];
                }
            }
        }
    }

    /// Fertile neighbors with more than an endowment pay one for a child on a free cell nearby.
    #[instrument(level = "trace", skip_all)]
    pub(crate) fn breed(&mut self, ages: [u32; 2], next: u32, flows: &mut Flows) {
        self.rank(Purpose::Mating);
        let order = std::mem::take(&mut self.order);
        self.mated.clear();
        self.mated.resize(self.agents.len(), false);
        for &(_, slot) in &order {
            if !self.is_fertile(slot, ages, next) {
                continue;
            }
            let position = self.agents[slot as usize].position;
            let partner = self
                .config
                .neighbors(position)
                .map(|cell| self.sites[cell as usize])
                .filter(|&other| other != VACANT && self.is_fertile(other, ages, next))
                .max_by_key(|&other| {
                    (self.draw(Purpose::Mating, self.agents[other as usize].id), other)
                });
            let Some(partner) = partner else { continue };
            let cradle = self
                .config
                .neighbors(position)
                .chain(self.config.neighbors(self.agents[partner as usize].position))
                .filter(|&cell| self.sites[cell as usize] == VACANT)
                .max_by_key(|&cell| (self.riches(cell), self.precedence(cell), Reverse(cell)));
            if let Some(cradle) = cradle {
                self.deliver([slot, partner], cradle, next, flows);
            }
        }
        self.order = order;
    }

    /// Newborns are too young, so every fertile slot has an entry in `mated`.
    fn is_fertile(&self, slot: u32, [from, until]: [u32; 2], next: u32) -> bool {
        let agent = &self.agents[slot as usize];
        let endowed = |good: usize| agent.wealth[good] > u64::from(self.config.wealth);
        (from..=until).contains(&agent.age(next))
            && (0..self.config.goods()).all(endowed)
            && !self.mated[slot as usize]
    }

    /// Units of all goods on a cell.
    fn riches(&self, cell: u32) -> u64 {
        let on = |land: &Vec<u32>| land.get(cell as usize).map_or(0, |&units| u64::from(units));
        self.land.iter().map(on).sum()
    }

    /// Decides between cells with as many goods.
    fn precedence(&self, cell: u32) -> u64 {
        match self.config.ties {
            Ties::Random => self.draw(Purpose::Cradle, cell),
            Ties::Index => 0,
        }
    }

    fn deliver(&mut self, slots: [u32; 2], position: u32, next: u32, flows: &mut Flows) {
        let parents = slots.map(|slot| self.agents[slot as usize]);
        let id = self.identities;
        let bits = self.draw(Purpose::Heredity, id);
        let inherit = |trait_index: u32| &parents[usize::from(bits >> trait_index & 1 == 1)];
        let mut child = Agent {
            id,
            position,
            vision: inherit(0).vision,
            metabolism: [inherit(1).metabolism[0], inherit(2).metabolism[1]],
            born: i32::try_from(next).expect("ticks are limited"),
            lifespan: inherit(3).lifespan,
            wealth: [0; 2],
            cash: 0,
            deposit: 0,
            income: 0,
            origin: Some(Origin {
                parents: parents.map(|parent| parent.id),
                wealth: parents.iter().flat_map(|parent| parent.wealth).sum(),
            }),
        };
        let price = self.config.wealth;
        for good in 0..self.config.goods() {
            // The proposer pays the odd unit.
            for (slot, share) in slots.into_iter().zip([price.div_ceil(2), price / 2]) {
                self.agents[slot as usize].wealth[good] -= u64::from(share);
            }
            child.wealth[good] = price.into();
            flows.endowed[good] += u64::from(price);
        }
        for slot in slots {
            self.mated[slot as usize] = true;
        }
        self.sites[position as usize] =
            u32::try_from(self.agents.len()).expect("at most one agent per cell");
        self.agents.push(child);
        self.identities += 1;
        flows.births += 1;
    }
}
