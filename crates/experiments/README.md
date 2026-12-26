# sugarscape-experiments

Everything around the engine that touches the outside world: experiment files,
result directories, worker threads, clocks, and the tracing subscriber.

`Experiment` turns untrusted TOML into validated arms. `Study` runs them, one
root span per arm and seed, and writes each arm as a directory holding
`manifest.json`, a Parquet file of ticks, and a final snapshot per seed. An
arm's manifest is enough to replay it. Results do not depend on the number of
workers, and a finished study appears under its final name in one rename.

`Experiment::sample` runs the same arms in memory and returns the observations, for Python.

`Threads` lends threads to a single world. Studies do not use it, because whole
seeds on separate threads scale better; `sugarscape benchmark --threads` does.
