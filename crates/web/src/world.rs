use serde_json::json;
use sugarscape_engine::{Config, Flows, Intervention, Simulation};
use sugarscape_experiments::{Arm, Experiment};
use sugarscape_metrics::Metrics;
use sugarscape_view::Frame;
use wasm_bindgen::prelude::*;

/// One world for a page to watch. Every number it hands out is the engine's own.
#[wasm_bindgen]
#[derive(Debug)]
pub struct World {
    simulation: Simulation,
    /// Shocks and interventions the world follows from a study, or none.
    arm: Arm,
    /// Length of the study it came from, if it came from one.
    ticks: Option<u32>,
}

#[wasm_bindgen]
impl World {
    /// The settings of a world that sets nothing, as JSON.
    #[must_use]
    pub fn defaults() -> String {
        serde_json::to_string(&Config::default()).expect("settings are JSON")
    }

    /// Found a world from settings written as JSON, in the shape of `Config`.
    ///
    /// # Errors
    ///
    /// Refuses settings the engine refuses.
    pub fn found(settings: &str) -> Result<World, JsError> {
        let config: Config = serde_json::from_str(settings)?;
        let arm =
            Arm { name: String::new(), config, shocks: Vec::new(), interventions: Vec::new() };
        Self::follow(arm, None, None)
    }

    /// Describe an experiment file: its name, length, seeds, and arms, as JSON.
    ///
    /// # Errors
    ///
    /// Refuses a file the command line refuses.
    pub fn design(text: &str) -> Result<String, JsError> {
        let experiment = Experiment::parse(text).map_err(|error| refuse(&*error))?;
        let arms: Vec<_> = experiment.arms.iter().map(|arm| &arm.name).collect();
        let Experiment { name, ticks, seed, replications, .. } = experiment;
        Ok(json!({ "name": name, "ticks": ticks, "seed": seed, "replications": replications, "arms": arms })
            .to_string())
    }

    /// Found one run of a study: an arm of an experiment file, with one of its seeds. It follows
    /// the arm's shocks and interventions, so it lives through what the study's run did.
    ///
    /// # Errors
    ///
    /// Refuses a file the command line refuses, and an arm the file does not have.
    pub fn open(text: &str, arm: usize, seed: u64) -> Result<World, JsError> {
        let experiment = Experiment::parse(text).map_err(|error| refuse(&*error))?;
        let ticks = experiment.ticks;
        let arm = experiment.arms.into_iter().nth(arm).ok_or(JsError::new("no such arm"))?;
        Self::follow(arm, Some(seed), Some(ticks))
    }

    /// Continue a world from a snapshot, such as one a study wrote.
    ///
    /// # Errors
    ///
    /// Refuses a snapshot the engine cannot read.
    pub fn restore(snapshot: &[u8]) -> Result<World, JsError> {
        let simulation = Simulation::restore(snapshot)?;
        let config = simulation.config().clone();
        let arm =
            Arm { name: String::new(), config, shocks: Vec::new(), interventions: Vec::new() };
        Ok(Self { simulation, arm, ticks: None })
    }

    fn follow(arm: Arm, seed: Option<u64>, ticks: Option<u32>) -> Result<Self, JsError> {
        let seed = seed.unwrap_or(arm.config.seed);
        let simulation = Simulation::new(Config { seed, ..arm.config.clone() })?;
        Ok(Self { simulation, arm, ticks })
    }

    /// Advance one tick, and give what the study would record of it, as JSON in the shape of
    /// `Metrics`.
    ///
    /// # Errors
    ///
    /// Passes on what the engine refuses.
    pub fn step(&mut self) -> Result<String, JsError> {
        let flows = self.arm.step(&mut self.simulation).map_err(|error| refuse(&*error))?;
        Ok(self.measure(&flows))
    }

    /// Statistics of the world as it stands, with no flows, as JSON in the shape of `Metrics`.
    #[must_use]
    pub fn observe(&self) -> String {
        self.measure(&Flows::default())
    }

    fn measure(&self, flows: &Flows) -> String {
        let metrics = Metrics::observe(&self.simulation, flows);
        serde_json::to_string(&metrics).expect("statistics are JSON")
    }

    /// Change the running world before the next tick, with an `Intervention` written as JSON,
    /// such as `{"regrowth": 2}`.
    ///
    /// # Errors
    ///
    /// Refuses a change the engine refuses, which leaves the world as it was.
    pub fn intervene(&mut self, change: &str) -> Result<(), JsError> {
        let change: Intervention = serde_json::from_str(change)?;
        self.simulation.intervene(&change)?;
        Ok(())
    }

    /// Red, green, blue, and opacity of every pixel of a `Frame`.
    #[must_use]
    pub fn frame(&self, scale: u32, focus: Option<u32>) -> Vec<u8> {
        let frame = Frame::paint(&self.simulation, scale, focus);
        let (pixels, _) = frame.pixels.as_chunks::<3>();
        pixels.iter().flat_map(|&[red, green, blue]| [red, green, blue, 255]).collect()
    }

    /// The agent standing on a cell, as JSON, if anyone does.
    #[must_use]
    pub fn agent(&self, cell: u32) -> Option<String> {
        let tick = self.simulation.tick();
        let agent = self.simulation.agents().iter().find(|agent| agent.position == cell)?;
        let parents = agent.origin.map(|origin| origin.parents);
        let described = json!({
            "id": agent.id,
            "age": agent.age(tick),
            "lifespan": agent.lifespan,
            "vision": agent.vision,
            "metabolism": agent.metabolism,
            "wealth": agent.wealth,
            "cash": agent.cash,
            "deposit": agent.deposit,
            "parents": parents,
        });
        Some(described.to_string())
    }

    /// Where an agent stands, if it lives.
    #[must_use]
    pub fn position(&self, id: u32) -> Option<u32> {
        let agents = self.simulation.agents();
        let slot = agents.binary_search_by_key(&id, |agent| agent.id).ok()?;
        Some(agents[slot].position)
    }

    /// Goods held by every living agent, sugar and spice together.
    #[must_use]
    pub fn holdings(&self) -> Vec<u64> {
        self.simulation.agents().iter().map(|agent| agent.wealth.iter().sum()).collect()
    }

    /// Settings now in force, as JSON in the shape of `Config`.
    #[must_use]
    pub fn settings(&self) -> String {
        serde_json::to_string(self.simulation.config()).expect("settings are JSON")
    }

    /// Cells per row.
    #[must_use]
    pub fn columns(&self) -> u32 {
        self.simulation.config().width
    }

    /// Rows of cells.
    #[must_use]
    pub fn rows(&self) -> u32 {
        self.simulation.config().height
    }

    /// Completed ticks.
    #[must_use]
    pub fn tick(&self) -> u32 {
        self.simulation.tick()
    }

    /// Length of the study the world came from, if it came from one.
    #[must_use]
    pub fn ticks(&self) -> Option<u32> {
        self.ticks
    }

    /// The hash of the state that `sugarscape replay` and a study's manifest compare.
    #[must_use]
    pub fn fingerprint(&self) -> String {
        self.simulation.fingerprint()
    }

    /// The state, to restore later.
    #[must_use]
    pub fn snapshot(&self) -> Vec<u8> {
        self.simulation.snapshot()
    }
}

fn refuse(error: &dyn std::error::Error) -> JsError {
    JsError::new(&error.to_string())
}
