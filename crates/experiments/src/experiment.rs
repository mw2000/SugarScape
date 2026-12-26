use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use sugarscape_engine::{Config, Government, Intervention};
use toml::{Table, Value};

use crate::Error;

/// Sugar removed from every cell at the start of one tick.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Shock {
    /// Completed ticks when the shock arrives.
    pub tick: u32,
    /// Most sugar removed per cell.
    pub amount: u32,
}

/// A change to a running world, and the completed ticks after which it comes.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Timed {
    /// Completed ticks when the change arrives, before the next tick.
    pub tick: u32,
    /// What changes.
    pub intervention: Intervention,
}

/// One treatment, applied to every seed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Arm {
    /// Directory name of its results.
    pub name: String,
    /// World it is founded as, before a seed is assigned. With a branch, the control's.
    pub config: Config,
    /// Shocks in tick order.
    pub shocks: Vec<Shock>,
    /// Changes in tick order. With a branch, those that make the arm differ from the control
    /// come at the branch.
    pub interventions: Vec<Timed>,
}

/// A validated design: the first arm is the control.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Experiment {
    /// Directory name of the study.
    pub name: String,
    /// Length of every run.
    pub ticks: u32,
    /// First seed.
    pub seed: u64,
    /// Number of consecutive seeds.
    pub replications: u32,
    /// Ticks shared by all arms of a seed before they diverge. Zero means none.
    pub branch: u32,
    /// Ticks between recorded fingerprints.
    pub checkpoint: u32,
    /// Treatments, control first.
    pub arms: Vec<Arm>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    version: u32,
    name: String,
    ticks: u32,
    seed: u64,
    replications: u32,
    #[serde(default)]
    branch: u32,
    #[serde(default = "File::checkpoint")]
    checkpoint: u32,
    #[serde(default)]
    world: Table,
    #[serde(default)]
    arms: Vec<Overrides>,
    #[serde(default)]
    sweep: Table,
}

impl File {
    fn checkpoint() -> u32 {
        50
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Overrides {
    name: String,
    #[serde(default)]
    world: Table,
    #[serde(default)]
    shocks: Vec<Shock>,
    #[serde(default)]
    interventions: Vec<Change>,
}

/// Changes to a running world, as a file gives them.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Change {
    tick: u32,
    /// Settings that may change while a world runs, by dotted name.
    #[serde(default)]
    world: Table,
    /// Share of every firm's capital destroyed, in basis points.
    #[serde(default)]
    destroy_capital: Option<u32>,
}

impl Experiment {
    /// Version of the experiment file format.
    pub const VERSION: u32 = 1;
    /// Longest run.
    pub const TICKS_MAX: u32 = 100_000;
    /// Most seeds per arm.
    pub const REPLICATIONS_MAX: u32 = 10_000;
    /// Most arms, including every combination of a sweep.
    pub const ARMS_MAX: usize = 1_000;
    /// Longest name.
    pub const NAME_BYTES_MAX: usize = 100;

    /// Read and validate an experiment file.
    ///
    /// # Errors
    ///
    /// Describes the first problem that would keep any arm from running.
    pub fn parse(text: &str) -> Result<Self, Error> {
        Self::design(toml::from_str(text)?)
    }

    /// Validate the contents of an experiment file that were written as JSON.
    ///
    /// # Errors
    ///
    /// Describes the first problem that would keep any arm from running.
    pub fn parse_json(text: &str) -> Result<Self, Error> {
        Self::design(serde_json::from_str(text)?)
    }

    fn design(file: File) -> Result<Self, Error> {
        if file.version != Self::VERSION {
            return Err(format!("unsupported experiment version {}", file.version).into());
        }
        let arms = match (file.arms.is_empty(), file.sweep.is_empty()) {
            (false, true) => file.arms,
            (true, false) => Self::combinations(&file.sweep)?,
            _ => return Err("give either [[arms]] or [sweep]".into()),
        };
        let mut built: Vec<Arm> = Vec::with_capacity(arms.len());
        for arm in arms {
            let control = (file.branch > 0).then(|| built.first().map(|arm| &arm.config));
            built.push(Self::arm(&file.world, arm, control.flatten(), file.branch)?);
        }
        let arms = built;
        let experiment = Self {
            name: file.name,
            ticks: file.ticks,
            seed: file.seed,
            replications: file.replications,
            branch: file.branch,
            checkpoint: file.checkpoint,
            arms,
        };
        experiment.validate()?;
        Ok(experiment)
    }

    /// The seeds, in order.
    pub(crate) fn seeds(&self) -> impl Iterator<Item = u64> {
        (0..u64::from(self.replications)).map(|offset| self.seed + offset)
    }

    /// Cartesian product of the axes, after an unmodified base arm.
    fn combinations(sweep: &Table) -> Result<Vec<Overrides>, Error> {
        let mut worlds = vec![(Vec::new(), Table::new())];
        for (axis, values) in sweep {
            let values = values.as_array().filter(|values| !values.is_empty());
            let values = values.ok_or_else(|| format!("sweep.{axis} must be a non-empty array"))?;
            if worlds.len().saturating_mul(values.len()) >= Self::ARMS_MAX {
                return Err(format!("a sweep is limited to {} arms", Self::ARMS_MAX).into());
            }
            worlds = worlds
                .iter()
                .flat_map(|(labels, world)| {
                    values.iter().map(move |value| {
                        let (mut labels, mut world) = (labels.clone(), world.clone());
                        labels.push(Self::label(axis, value));
                        world.insert(axis.clone(), value.clone());
                        (labels, world)
                    })
                })
                .collect();
        }
        let arm =
            |name, world| Overrides { name, world, shocks: Vec::new(), interventions: Vec::new() };
        let base = arm("base".into(), Table::new());
        let swept = worlds.into_iter().map(|(labels, world)| arm(labels.join("_"), world));
        Ok(std::iter::once(base).chain(swept).collect())
    }

    /// `vision = [1, 5]` becomes `vision-1-5`.
    fn label(axis: &str, value: &Value) -> String {
        let value = value.to_string();
        let parts =
            value.split(|c: char| !c.is_ascii_alphanumeric()).filter(|part| !part.is_empty());
        axis.split('.').chain(parts).collect::<Vec<_>>().join("-")
    }

    /// Set a value in a world. `government.transfer` keeps the government's other settings, where
    /// `government` would replace them all.
    fn assign(world: &mut Table, path: &str, value: Value) -> Option<()> {
        let mut table = world;
        let mut keys = path.split('.');
        let last = keys.next_back()?;
        for key in keys {
            let inner = table.entry(key).or_insert_with(|| Value::Table(Table::new()));
            table = inner.as_table_mut()?;
        }
        table.insert(last.into(), value);
        Some(())
    }

    fn arm(
        world: &Table,
        overrides: Overrides,
        control: Option<&Config>,
        branch: u32,
    ) -> Result<Arm, Error> {
        let name = overrides.name;
        let fail = |error: &dyn std::fmt::Display| format!("arm {name}: {error}");
        let mut merged = world.clone();
        for (path, value) in overrides.world {
            Self::assign(&mut merged, &path, value)
                .ok_or_else(|| fail(&format!("{path} is not a setting")))?;
        }
        if merged.contains_key("seed") {
            return Err("set the seed at the top level, not in a world".into());
        }
        let own = Self::config(merged.clone()).map_err(|error| fail(&error))?;
        let mut now = own.clone();
        // Branched arms live in the control's world and turn into their own at the branch.
        let (config, mut interventions) = match control {
            Some(control) => {
                let changes = Self::changes(control, &own).map_err(|error| fail(&error))?;
                let at = |intervention| Timed { tick: branch, intervention };
                (control.clone(), changes.into_iter().map(at).collect())
            }
            None => (own, Vec::new()),
        };
        for change in overrides.interventions {
            for (path, value) in change.world {
                Self::assign(&mut merged, &path, value)
                    .ok_or_else(|| fail(&format!("{path} is not a setting")))?;
            }
            let next = Self::config(merged.clone()).map_err(|error| fail(&error))?;
            let at = |intervention| Timed { tick: change.tick, intervention };
            let changes = Self::changes(&now, &next).map_err(|error| fail(&error))?;
            interventions.extend(changes.into_iter().map(at));
            if let Some(share) = change.destroy_capital {
                if share > Government::WHOLE || next.industry.is_none() {
                    return Err(fail(&"destroy_capital needs an industry and at most 10000").into());
                }
                interventions.push(at(Intervention::Destruction(share)));
            }
            now = next;
        }
        Ok(Arm { name, config, shocks: overrides.shocks, interventions })
    }

    fn config(world: Table) -> Result<Config, Error> {
        let config = Config::deserialize(Value::Table(world))?;
        config.validate()?;
        Ok(config)
    }

    /// The interventions that turn a running world into another. Everything else is structural:
    /// it shaped the world from its founding. A vote would have moved the tax by any later tick,
    /// so no change could say what else to keep.
    fn changes(from: &Config, to: &Config) -> Result<Vec<Intervention>, Error> {
        let mut changes = Vec::new();
        let mut rest = to.clone();
        match (&from.government, &to.government) {
            (Some(old), Some(new)) if old != new => {
                if old.vote.is_some() {
                    return Err("a government that holds votes has moved its tax by then, so \
                                no change can say what else to keep"
                        .into());
                }
                if !new.is_bound_like(old) {
                    return Err("the period, the mint, and the vote bind a government, so \
                                they cannot change while it governs"
                        .into());
                }
                changes.push(Intervention::Policy(new.clone()));
                rest.government.clone_from(&from.government);
            }
            _ => {}
        }
        if from.inheritance != to.inheritance {
            changes.push(Intervention::Inheritance(to.inheritance));
            rest.inheritance = from.inheritance;
        }
        if from.regrowth != to.regrowth {
            changes.push(Intervention::Regrowth(to.regrowth));
            rest.regrowth = from.regrowth;
        }
        if from.trade != to.trade {
            changes.push(Intervention::Trade(to.trade));
            rest.trade = from.trade;
        }
        if let (Some(old), Some(new)) = (from.industry, &mut rest.industry) {
            if old.productivity != new.productivity {
                changes.push(Intervention::Productivity(new.productivity));
            }
            if old.automation != new.automation {
                changes.push(Intervention::Automation(new.automation));
            }
            if old.entrants != new.entrants {
                changes.push(Intervention::Entry(new.entrants));
            }
            (new.productivity, new.automation, new.entrants) =
                (old.productivity, old.automation, old.entrants);
        }
        if let (Some(old), Some(new)) = (from.credit, &mut rest.credit) {
            let terms = |credit: &sugarscape_engine::Credit| {
                (credit.leverage, credit.interest, credit.collateral)
            };
            if terms(&old) != terms(new) {
                let (leverage, interest, collateral) = terms(new);
                changes.push(Intervention::Lending { leverage, interest, collateral });
            }
            (new.leverage, new.interest, new.collateral) = terms(&old);
        }
        match Self::first_difference(&serde_json::to_value(from)?, &serde_json::to_value(&rest)?) {
            None => Ok(changes),
            Some(path) => Err(format!(
                "{path} is structural: it shapes a world from its founding and cannot change \
                 while the world runs. A running world can take other rates and transfers of \
                 its government, inheritance, regrowth, trade, industry.productivity, \
                 industry.automation, industry.entrants, credit.leverage, credit.interest, \
                 credit.collateral, and destroy_capital. Compare worlds that differ in {path} without a branch."
            )
            .into()),
        }
    }

    /// The dotted name of the first setting in which two worlds differ.
    fn first_difference(a: &serde_json::Value, b: &serde_json::Value) -> Option<String> {
        match (a, b) {
            (serde_json::Value::Object(a), serde_json::Value::Object(b)) => {
                let keys = a.keys().chain(b.keys().filter(|key| !a.contains_key(*key)));
                keys.into_iter().find_map(|key| {
                    let null = serde_json::Value::Null;
                    let (x, y) = (a.get(key).unwrap_or(&null), b.get(key).unwrap_or(&null));
                    match (x.is_object() && y.is_object(), x == y) {
                        (_, true) => None,
                        (true, false) => {
                            Self::first_difference(x, y).map(|inner| format!("{key}.{inner}"))
                        }
                        (false, false) => Some(key.clone()),
                    }
                })
            }
            _ => (a != b).then(String::new),
        }
    }

    fn validate(&self) -> Result<(), Error> {
        let checks = [
            ((1..=Self::TICKS_MAX).contains(&self.ticks), "ticks out of range"),
            (
                (1..=Self::REPLICATIONS_MAX).contains(&self.replications),
                "replications out of range",
            ),
            (self.seed.checked_add(self.replications.into()).is_some(), "seeds overflow"),
            (self.branch < self.ticks, "branch must come before the last tick"),
            (self.checkpoint >= 1, "checkpoint must be positive"),
            (self.arms.len() <= Self::ARMS_MAX, "too many arms"),
            (Self::is_name(&self.name), "names use only a-z, A-Z, 0-9, - and _"),
        ];
        if let Some((_, broken)) = checks.iter().find(|(holds, _)| !holds) {
            return Err((*broken).into());
        }
        let mut names = BTreeSet::new();
        for arm in &self.arms {
            let name = &arm.name;
            if !Self::is_name(name) {
                return Err(format!("arm {name:?}: names use only a-z, A-Z, 0-9, - and _").into());
            }
            // Case-insensitive file systems would merge names that differ only in case.
            if !names.insert(name.to_ascii_lowercase()) {
                return Err(format!("arm {name}: duplicate name").into());
            }
            if !arm.interventions.is_sorted_by_key(|change| change.tick) {
                return Err(format!("arm {name}: interventions must come in tick order").into());
            }
            if let Some(late) = arm
                .interventions
                .iter()
                .find(|change| !(self.branch..self.ticks).contains(&change.tick))
            {
                return Err(format!(
                    "arm {name}: an intervention at tick {} comes outside the branch and the last \
                     tick",
                    late.tick
                )
                .into());
            }
            if !arm.shocks.is_sorted_by(|a, b| a.tick < b.tick) {
                return Err(format!("arm {name}: shocks must have increasing ticks").into());
            }
            for shock in &arm.shocks {
                let timely = (self.branch..self.ticks).contains(&shock.tick);
                if !timely || !(1..=arm.config.capacity).contains(&shock.amount) {
                    return Err(format!("arm {name}: shock out of range: {shock:?}").into());
                }
            }
        }
        Ok(())
    }

    /// Names become directories, so nothing else may pass.
    fn is_name(name: &str) -> bool {
        (1..=Self::NAME_BYTES_MAX).contains(&name.len())
            && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    }
}
