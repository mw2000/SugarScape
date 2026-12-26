# sugarscape-experiments

Everything around the engine that touches the outside world: experiment files,
result directories, worker threads, clocks, and the tracing subscriber.

`Experiment` turns untrusted TOML into validated arms. `Study` runs them, one
root span per arm and seed, and writes each arm as a directory holding
`manifest.json`, a Parquet file of ticks, and a final snapshot per seed. An
arm's manifest is enough to replay it. Results do not depend on the number of
workers, and a finished study appears under its final name in one rename.

`Record` seals a study with `study.json`: the command, program, model and
machine, and a BLAKE3 hash of every other file. `sugarscape validate` checks the
hashes, that the files are exactly those the experiment implies, that each
manifest describes its arm, that each table has a row per tick ending in the
manifest's observations, and that each snapshot restores to the last
fingerprint. It does not simulate, so it cannot check the fingerprints or the
rows of a table before the last: someone who edits one and updates its hash
passes. `sugarscape reproduce` runs the study again and compares every file.

`Experiment::sample` runs the same arms in memory and returns the observations, for Python.

`Threads` lends threads to a single world. Studies do not use it, because whole
seeds on separate threads scale better; `sugarscape benchmark --threads` does.
