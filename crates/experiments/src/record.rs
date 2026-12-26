use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process;

use serde::{Deserialize, Serialize};
use sugarscape_engine::Simulation;

use crate::study::Study;
use crate::{Arm, Error, Experiment, Manifest, Run};

/// The machine a study ran on. Results do not depend on it on 64-bit little-endian hosts.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Platform {
    pub(crate) os: String,
    pub(crate) arch: String,
    /// Hardware threads the program could use.
    pub(crate) threads: usize,
}

/// What a study directory holds: where it came from, and the hash of every other file in it.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Record {
    /// Version of this record.
    pub(crate) format: u32,
    /// Version of the program that wrote the study.
    pub(crate) program: String,
    /// Version of the engine's transition.
    pub(crate) model: u32,
    /// The command that wrote the study, as given in the directory it ran in.
    pub(crate) command: String,
    /// The command that checks the study without simulating, and the one that repeats it.
    pub(crate) checks: [String; 2],
    pub(crate) platform: Platform,
    /// Worker threads. They cannot change a result.
    pub(crate) workers: usize,
    /// BLAKE3 of every other file, by its path in the study with `/` between directories.
    pub(crate) files: BTreeMap<String, String>,
}

impl Record {
    pub(crate) const FILE: &str = "study.json";
    const FORMAT: u32 = 1;

    /// Hash every file of a written study, and add the record. `published` is the name the study
    /// will have once it is complete.
    pub(crate) fn seal(
        directory: &Path,
        published: &str,
        command: &str,
        workers: usize,
    ) -> Result<(), Error> {
        let files = Self::files(directory)?
            .into_iter()
            .map(|(name, path)| Ok((name, blake3::hash(&fs::read(path)?).to_hex().to_string())))
            .collect::<Result<_, Error>>()?;
        let record = Self {
            format: Self::FORMAT,
            program: env!("CARGO_PKG_VERSION").into(),
            model: Simulation::VERSION,
            command: command.into(),
            checks: [
                format!("sugarscape validate {published}"),
                format!("sugarscape reproduce {published}"),
            ],
            platform: Platform {
                os: std::env::consts::OS.into(),
                arch: std::env::consts::ARCH.into(),
                threads: std::thread::available_parallelism()?.get(),
            },
            workers,
            files,
        };
        fs::write(directory.join(Self::FILE), serde_json::to_string_pretty(&record)?)?;
        Ok(())
    }

    /// Load the record of a study, written by this model.
    fn load(directory: &Path) -> Result<Self, Error> {
        let path = directory.join(Self::FILE);
        let text =
            fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        let record: Self =
            serde_json::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))?;
        if record.format != Self::FORMAT || record.model != Simulation::VERSION {
            return Err(format!(
                "{}: written by model {} in format {}, and this program runs model {}",
                path.display(),
                record.model,
                record.format,
                Simulation::VERSION
            )
            .into());
        }
        Ok(record)
    }

    /// Check a study's files against one another without simulating: the hashes, the set of
    /// files the experiment implies, each manifest against its arm, each table against its run,
    /// and each final state against its last fingerprint.
    pub(crate) fn validate(directory: &Path) -> Result<Experiment, Error> {
        let record = Self::load(directory)?;
        record.verify(directory)?;
        let source = fs::read_to_string(directory.join(Study::SOURCE))?;
        let experiment =
            Experiment::parse(&source).map_err(|error| format!("{}: {error}", Study::SOURCE))?;
        let seeds: Vec<u64> = experiment.seeds().collect();
        let mut expected = BTreeSet::from([Study::SOURCE.to_owned()]);
        for arm in &experiment.arms {
            expected.insert(format!("{}/{}", arm.name, Manifest::FILE));
            for seed in &seeds {
                expected.insert(format!("{}/{seed}.parquet", arm.name));
                expected.insert(format!("{}/{seed}.snapshot", arm.name));
            }
        }
        if let Some(name) = expected.iter().find(|name| !record.files.contains_key(*name)) {
            return Err(format!("{name} is missing from the record").into());
        }
        if let Some(name) = record.files.keys().find(|name| !expected.contains(*name)) {
            return Err(format!("{name} is not a file of experiment {}", experiment.name).into());
        }
        for arm in &experiment.arms {
            let manifest = Manifest::load(&directory.join(&arm.name))?;
            Self::agree(&experiment, arm, &manifest, &seeds)
                .map_err(|error| format!("{}/{}: {error}", arm.name, Manifest::FILE))?;
            for run in &manifest.runs {
                Self::check_run(&directory.join(&arm.name), experiment.ticks, run)
                    .map_err(|error| format!("{}, seed {}: {error}", arm.name, run.seed))?;
            }
        }
        Ok(experiment)
    }

    /// Validate a study, run its experiment again, and require the same files. Manifests may
    /// differ only in the version of the program.
    pub(crate) fn reproduce(directory: &Path, workers: usize) -> Result<usize, Error> {
        let experiment = Self::validate(directory)?;
        let record = Self::load(directory)?;
        let source = fs::read_to_string(directory.join(Study::SOURCE))?;
        let parent = std::env::temp_dir().join(format!("sugarscape-reproduce-{}", process::id()));
        if parent.exists() {
            fs::remove_dir_all(&parent)?;
        }
        fs::create_dir_all(&parent)?;
        let command = format!("sugarscape reproduce {}", directory.display());
        let compared = Study::execute(&experiment, &source, &parent, workers, &command)
            .and_then(|again| Self::compare(&record, directory, &again));
        fs::remove_dir_all(&parent)?;
        compared
    }

    /// Require exactly the recorded files, each with its recorded bytes.
    fn verify(&self, directory: &Path) -> Result<(), Error> {
        let present = Self::files(directory)?;
        if let Some(extra) = present.keys().find(|name| !self.files.contains_key(*name)) {
            return Err(format!("{extra} is not part of the study").into());
        }
        for (name, hash) in &self.files {
            let path = present.get(name).ok_or_else(|| format!("{name} is missing"))?;
            if blake3::hash(&fs::read(path)?).to_hex().as_str() != hash {
                return Err(format!("{name} has changed since the study was written").into());
            }
        }
        Ok(())
    }

    /// A manifest describes its arm exactly, with one run per seed that ends at the last tick.
    fn agree(
        experiment: &Experiment,
        arm: &Arm,
        manifest: &Manifest,
        seeds: &[u64],
    ) -> Result<(), Error> {
        let disagreement = [
            ("experiment", manifest.experiment == experiment.name),
            ("arm", manifest.arm == arm.name),
            ("ticks", manifest.ticks == experiment.ticks),
            ("branch", manifest.branch == experiment.branch),
            ("checkpoint", manifest.checkpoint == experiment.checkpoint),
            ("config", manifest.config == arm.config),
            ("shocks", manifest.shocks == arm.shocks),
            ("interventions", manifest.interventions == arm.interventions),
            ("seeds", manifest.runs.iter().map(|run| run.seed).eq(seeds.iter().copied())),
        ]
        .into_iter()
        .find(|(_, agrees)| !agrees);
        match disagreement {
            Some((field, _)) => Err(format!("{field} differs from {}", Study::SOURCE).into()),
            None => Ok(()),
        }
    }

    /// A run's table has a row per tick ending in the recorded observations, and its final
    /// state restores to the recorded last fingerprint.
    fn check_run(files: &Path, ticks: u32, run: &Run) -> Result<(), Error> {
        let last = run.checkpoints.last().filter(|last| last.tick == ticks);
        let last = last.ok_or("the checkpoints do not end at the last tick")?;
        let (rows, same) = run.last.check_parquet(&files.join(format!("{}.parquet", run.seed)))?;
        if rows != usize::try_from(ticks)? || !same {
            return Err(
                format!("the table has {rows} rows, or its last is not the manifest's").into()
            );
        }
        let simulation =
            Simulation::restore(&fs::read(files.join(format!("{}.snapshot", run.seed)))?)?;
        if simulation.tick() != ticks || simulation.fingerprint() != last.fingerprint {
            return Err("the final state is not the one fingerprinted".into());
        }
        Ok(())
    }

    /// The first recorded file that the rerun did not write identically.
    fn compare(record: &Self, directory: &Path, again: &Path) -> Result<usize, Error> {
        for name in record.files.keys() {
            let (before, after) = (fs::read(directory.join(name))?, fs::read(again.join(name))?);
            let same = if name.ends_with(Manifest::FILE) {
                let before: Manifest = serde_json::from_slice(&before)?;
                let after: Manifest = serde_json::from_slice(&after)?;
                Manifest { program: after.program.clone(), ..before } == after
            } else {
                before == after
            };
            if !same {
                return Err(format!("{name} differs when the experiment runs again").into());
            }
        }
        Ok(record.files.len())
    }

    /// Every file below a directory except the record, by path with `/`, in order.
    fn files(directory: &Path) -> Result<BTreeMap<String, PathBuf>, Error> {
        let mut files = BTreeMap::new();
        let mut pending = vec![(directory.to_path_buf(), String::new())];
        while let Some((path, prefix)) = pending.pop() {
            for entry in fs::read_dir(&path)? {
                let entry = entry?;
                let name =
                    entry.file_name().into_string().map_err(|_| "a name that is not text")?;
                let named = format!("{prefix}{name}");
                if entry.file_type()?.is_dir() {
                    pending.push((entry.path(), format!("{named}/")));
                } else if named != Self::FILE {
                    files.insert(named, entry.path());
                }
            }
        }
        Ok(files)
    }
}
