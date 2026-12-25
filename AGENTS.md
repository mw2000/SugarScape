# Working in this repository

- Run the checks in `CONTRIBUTING.md` before committing. Commit to `main` with Conventional Commits.
- `ARCHITECTURE.md` specifies the order of a tick. Change it in the same commit as the engine and as `crates/dst/src/oracle.rs`, which restates the rules independently. Never copy engine code into the oracle.
- Bump `VERSION` in `crates/engine/src/snapshot.rs` when a change alters any history or the snapshot layout.
- Keep IO, clocks, threads, environment variables, and floating point out of `crates/engine`. Money and resources are integers.
- Give every quantity a named source or sink in `Flows`, and extend the audit with it.
- Key new random decisions with a new `Purpose`, so that existing draws keep their values.
- Test through DST, fuzzing, and E2E. Do not add `#[cfg(test)]` modules. Prove a new check by planting the bug it should catch.
- Tracing: one root span per unit of work, `err` only on root spans, values as fields rather than in messages, and no event for something a span already shows. Per-tick spans are `debug`, phases are `trace`.
- `lib.rs` contains only private modules, each followed by its re-exports, and includes the crate's README. Do not suppress lints; no unsafe code.
- In `Cargo.toml`, list workspace crates first, then external ones, each by line length.
- Report measured results only, with the seeds and command that produced them. Do not create a `docs/` directory.
