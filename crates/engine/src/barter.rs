use tracing::instrument;

use crate::draws::Purpose;
use crate::simulation::VACANT;
use crate::{Agent, Flows, Simulation};

impl Simulation {
    /// Every pair of neighbors bargains once, in the order of the higher and then the lower draw.
    #[instrument(level = "trace", skip_all)]
    pub(crate) fn trade(&mut self, flows: &mut Flows) {
        self.rank(Purpose::Trade);
        let order = std::mem::take(&mut self.order);
        let mut partners = Vec::with_capacity(4);
        for &rank in &order {
            let slot = rank.1;
            partners.clear();
            partners.extend(
                self.config
                    .neighbors(self.agents[slot as usize].position)
                    .map(|cell| self.sites[cell as usize])
                    .filter(|&other| other != VACANT)
                    .map(|other| (self.draw(Purpose::Trade, self.agents[other as usize].id), other))
                    .filter(|&other| other < rank),
            );
            partners.sort_unstable();
            // Both sides of a torus two cells wide are the same neighbor.
            partners.dedup();
            for &(_, other) in partners.iter().rev() {
                self.bargain([slot as usize, other as usize], flows);
            }
        }
        self.order = order;
    }

    /// Exchange single units while both gain.
    fn bargain(&mut self, slots: [usize; 2], flows: &mut Flows) {
        let pair = self.agents.get_disjoint_mut(slots).expect("two living agents");
        for _ in 0..self.config.trade {
            let deal = [(0, 0), (0, 1), (1, 0), (1, 1)].into_iter().find_map(|(good, buyer)| {
                let price = Self::price(pair[buyer], pair[1 - buyer], good)?;
                Some((good, buyer, price))
            });
            let Some((good, buyer, price)) = deal else { break };
            let payment = 1 - good;
            pair[buyer].wealth[good] += 1;
            pair[buyer].wealth[payment] -= price;
            pair[1 - buyer].wealth[good] -= 1;
            pair[1 - buyer].wealth[payment] += price;
            flows.traded[good] += 1;
            flows.traded[payment] += price;
            flows.deals += 1;
        }
    }

    /// What one unit of a good costs in the other, if some whole price leaves both better off.
    ///
    /// Welfare is `sugar^a * spice^b` with the metabolisms as exponents. Its marginal rate of
    /// substitution falls as the good is bought, so a buyer whose rate after the deal is still at
    /// least the price gained on the way there. The seller mirrors this.
    fn price(buyer: &Agent, seller: &Agent, good: usize) -> Option<u64> {
        let payment = 1 - good;
        let needs = |agent: &Agent, good: usize| u128::from(agent.metabolism[good]);
        let holds = |agent: &Agent, good: usize| u128::from(agent.wealth[good]);

        let most = holds(buyer, payment) * needs(buyer, good)
            / ((holds(buyer, good) + 1) * needs(buyer, payment) + needs(buyer, good));
        let kept = (holds(seller, good) - 1) * needs(seller, payment);
        let margin = kept.checked_sub(needs(seller, good)).filter(|&margin| margin > 0)?;
        let least = (holds(seller, payment) * needs(seller, good)).div_ceil(margin);
        if least > most {
            return None;
        }
        // The geometric mean treats a price and its inverse alike.
        Some(u64::try_from((least * most).isqrt()).expect("no more than the buyer holds"))
    }
}
