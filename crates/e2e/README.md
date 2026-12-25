# sugarscape-e2e

Runs the real `sugarscape` binary, built next to this one, on real files.

```text
cargo build && cargo run -p sugarscape-e2e            # every scenario
cargo run -p sugarscape-e2e -- replay                 # those whose name contains "replay"
```
