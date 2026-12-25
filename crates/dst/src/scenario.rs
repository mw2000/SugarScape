use sugarscape_engine::Simulation;

use crate::{Case, Oracle, Random};

/// One full life of a world.
#[derive(Debug)]
pub struct Scenario;

impl Scenario {
    /// Run past extinction, checking every tick.
    pub fn run(case: &mut Case, random: &mut Random) {
        let config = case.config.clone();
        let mut simulation = Simulation::new(config.clone()).expect("drawn within the limits");
        let mut oracle = Oracle::found(&simulation);
        let mut resumed = simulation.clone();
        // Long enough to bury every founder, and for several generations where there are any.
        let ticks = config.lifespan[1] * if config.fertility.is_some() { 3 } else { 1 };
        let resume_at = random.within(0, ticks);

        for tick in 0..=ticks {
            if tick == resume_at {
                let snapshot = simulation.snapshot();
                resumed = Simulation::restore(&snapshot).expect("a snapshot restores");
                assert_eq!(resumed.snapshot(), snapshot, "restoring changed the state");
            }
            let shock = match random.below(8) {
                0 => config.capacity,
                1 => random.within(0, config.capacity),
                _ => 0,
            };
            case.shocks.push(shock);

            let expected = oracle.step(shock, &simulation);
            let flows = simulation.step(shock).expect("the shock is within capacity");
            assert_eq!(flows, expected, "flows at tick {tick}");
            oracle.compare(&simulation);
            assert_eq!(resumed.step(shock), Ok(flows), "resumed flows at tick {tick}");
            assert_eq!(resumed.fingerprint(), simulation.fingerprint(), "resumed state at {tick}");
        }

        if config.fertility.is_none() {
            assert!(simulation.agents().is_empty(), "someone outlived the lifespan");
        }
        let before = simulation.snapshot();
        assert!(simulation.step(config.capacity + 1).is_err(), "an impossible shock passed");
        assert_eq!(simulation.snapshot(), before, "a refused step changed the state");
    }
}
