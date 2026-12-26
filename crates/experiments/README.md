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

`Calibration` estimates whole-number settings by the simulated method of moments, from a file
described in [`calibration/`](../../calibration/README.md). A world's moment is the mean of a metric
over its ticks after `settle`, and the data are either a moments file or a known truth run on seeds of
its own. Every candidate runs on the same seeds. A `Latin` hypercube starts a compass search from its
best points, which polls single settings and then pairs, and halves its steps until steps of one improve
nothing. The objective weighs each target by one over its variance between worlds, averaged over the
design. The estimate is where the search ends; its uncertainty is a 95% confidence set. A candidate is
in it when Hotelling's test does not reject that its worlds made the data: with `K` targets, `S`
surviving worlds and `D` data worlds, `T = d'Ω⁻¹d / (1/S + 1/D)`, where `d` is the gap between the
means and `Ω` the covariance of the targets between the candidate's own worlds, is at most
`(S−1)K/(S−K) F₀.₉₅(K, S−K)`. Latin hypercubes in a box around the set, widened by an eighth of each
range, run until a round leaves the box unchanged. A setting's interval runs from its least to its
greatest value in the set, and the setting is unidentified when that spans over half its range.
Slopes from paired worlds a fifth of the range to either side of the estimate describe what each
setting moves.

`Threads` lends threads to a single world. Studies do not use it, because whole
seeds on separate threads scale better; `sugarscape benchmark --threads` does.
