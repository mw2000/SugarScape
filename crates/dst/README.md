# sugarscape-dst

Deterministic simulation testing, run by the `sim` binary. Each seed draws a
small hostile world and a shock history, and runs it past the death of every
founder, for several generations when there are births. Many worlds have money,
auctions, firms, banks that cannot survive their loans, and governments with
extreme tax rates or votes on them. Every tick is compared
with `Oracle`, a slow restatement of the rules that shares no code with the
engine and takes only its random draws, and with a second engine resumed from a
snapshot.

Agents may also act on their own, legally or not, and governments change their
policy. `Rollout` then plays a few worlds through a threaded `Batch` and
rebuilds its observations, masks, rewards, and scores from the same worlds
stepped one by one.

```text
cargo run -p sugarscape-dst -- 1 1000     # seeds 1 to 1000
```

The first failure is saved to `failures/` with its configuration and the
shocks up to the failing tick, and the command that reproduces it is printed.
Failing inputs are truncated at the failure, not minimized further.
