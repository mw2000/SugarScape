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
