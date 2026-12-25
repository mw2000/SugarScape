# sugarscape-dst

Deterministic simulation testing, run by the `sim` binary. Each seed draws a
small hostile world and a shock history, and runs it past the death of every
founder, for several generations when there are births. Many worlds have money,
auctions, and governments with extreme tax rates. Every tick is compared
with `Oracle`, a slow restatement of the rules that shares no code with the
engine and takes only its random draws, and with a second engine resumed from a
snapshot.

```text
cargo run -p sugarscape-dst -- 1 1000     # seeds 1 to 1000
```

The first failure is saved to `failures/` with its configuration and the
shocks up to the failing tick, and the command that reproduces it is printed.
Failing inputs are truncated at the failure, not minimized further.
