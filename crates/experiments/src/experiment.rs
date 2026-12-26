use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use sugarscape_engine::Config;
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

/// One treatment, applied to every seed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Arm {
    /// Directory name of its results.
    pub name: String,
    /// World, before a seed is assigned.
    pub config: Config,
    /// Shocks in tick order.
    pub shocks: Vec<Shock>,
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
        let arms =
            arms.into_iter().map(|arm| Self::arm(&file.world, arm)).collect::<Result<_, _>>()?;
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
        let base = Overrides { name: "base".into(), world: Table::new(), shocks: Vec::new() };
        let swept = worlds.into_iter().map(|(labels, world)| Overrides {
            name: labels.join("_"),
            world,
            shocks: Vec::new(),
        });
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

    fn arm(world: &Table, overrides: Overrides) -> Result<Arm, Error> {
        let mut merged = world.clone();
        for (path, value) in overrides.world {
            Self::assign(&mut merged, &path, value)
                .ok_or_else(|| format!("arm {}: {path} is not a setting", overrides.name))?;
        }
        if merged.contains_key("seed") {
            return Err("set the seed at the top level, not in a world".into());
        }
        let config = Config::deserialize(Value::Table(merged))
            .map_err(|error| format!("arm {}: {error}", overrides.name))?;
        config.validate().map_err(|error| format!("arm {}: {error}", overrides.name))?;
        Ok(Arm { name: overrides.name, config, shocks: overrides.shocks })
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
            if self.branch > 0 && !Self::is_reform(&arm.config, &self.arms[0].config) {
                return Err(format!(
                    "arm {name}: branched arms may differ only in shocks and in the rates and \
                     transfers of a government that holds no votes"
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

    /// Whether a running world can turn into another by a change of policy. A vote would have moved
    /// the tax by the time of the branch, so no arm could say what else to keep.
    fn is_reform(config: &Config, control: &Config) -> bool {
        let may_follow = match (&config.government, &control.government) {
            (Some(policy), Some(old)) => {
                policy == old || policy.is_bound_like(old) && old.vote.is_none()
            }
            (policy, old) => policy == old,
        };
        may_follow
            && Config { government: control.government.clone(), ..config.clone() } == *control
    }

    /// Names become directories, so nothing else may pass.
    fn is_name(name: &str) -> bool {
        (1..=Self::NAME_BYTES_MAX).contains(&name.len())
            && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    }
}
