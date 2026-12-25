# Contributing

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
RUSTDOCFLAGS='-D warnings' cargo doc --workspace --no-deps
cargo build --release --workspace
target/release/sim 1 20000       # deterministic simulation tests
target/release/fuzz 1 200000     # mutation fuzzing
target/release/e2e               # the real binary on real files

# The Python package, in a virtual environment with maturin and ruff:
cd crates/python && ruff check . && ruff format --check . && maturin develop --release
python check.py ../../target/release/sugarscape
```

A failing seed writes its input to `failures/` and prints the command that
reproduces it. Include that command in a bug report.

Commits follow Conventional Commits: `feat(engine): add a second resource`.

Conventions for code are in [`AGENTS.md`](AGENTS.md).
