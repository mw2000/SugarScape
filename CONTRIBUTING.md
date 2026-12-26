# Contributing

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
RUSTDOCFLAGS='-D warnings' cargo doc --workspace --no-deps
cargo build --release --workspace
target/release/sim 1 20000       # deterministic simulation tests
target/release/fuzz 1 200000     # mutation fuzzing
target/release/e2e               # the real binary on real files

# The Python package, in a virtual environment with maturin, ruff, pyright, and the package's extras
# plot, parquet, and rl:
ruff check --config crates/python/pyproject.toml notebooks
cd crates/python && ruff check . && ruff format --check . && pyright sugarscape
maturin develop --release && python check.py ../../target/release/sugarscape
jupyter execute ../../notebooks/*.ipynb
```

A failing seed writes its input to `failures/` and prints the command that
reproduces it. Include that command in a bug report.

Commits follow Conventional Commits: `feat(engine): add a second resource`.

A tag such as `v0.2.0` starts the release workflow, which checks macOS, builds wheels and programs, publishes
on PyPI, and drafts a release. PyPI must first name that workflow as a trusted publisher. Started by hand, the
workflow only builds.

Conventions for code are in [`AGENTS.md`](AGENTS.md).

## Add a mechanism

Gate 12 of the [roadmap](ROADMAP.md) accepts a mechanism with an account, an oracle, a measured cost,
and one study. The commits that added firms' prices and mixed ages touched these places, in this order:

1. **Settings.** A field of `Config` or of an institution in `crates/engine/src`, off by default, with
   limits in `Config::validate` that keep every sum inside `u64`. Python takes the same name in
   `crates/python/sugarscape/settings.py`; defaults come from the engine.
2. **Rule.** The phase of `Simulation` that owns it, in integers. A new random decision gets a new
   `Purpose` in `draws.rs`, so that existing draws keep their values.
3. **Account.** Every quantity it creates, destroys, or moves gets a field of `Flows` in `model.rs`, and
   `Simulation::audit` checks it. Add the row to the table in ADR 1 of
   [`ARCHITECTURE.md`](ARCHITECTURE.md).
4. **Oracle.** Restate the rule in `crates/dst/src/oracle.rs` without copying engine code, and change
   `ARCHITECTURE.md` in the same commit.
5. **State.** Write the new state in `snapshot.rs`, and bump its `VERSION` if any history or the layout
   changes.
6. **Attack.** Let `crates/dst/src/harness.rs` and `crates/fuzz/src/targets.rs` generate the setting, and
   add a scenario to `crates/e2e/src/scenarios.rs`. Plant a bug that the new check should catch, and see
   it fail.
7. **Observe.** New statistics go in `crates/metrics`, and reach Python's `ss.METRICS` from there.
8. **Measure and study.** Time it with `sugarscape benchmark --full`, then add an experiment file to
   [`experiments/`](experiments) and its result, seeds and command to
   [the notes](experiments/README.md).
