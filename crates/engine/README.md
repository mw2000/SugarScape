# sugarscape-engine

The scalar spatial economy. `Simulation::new` draws a cohort, `step` applies
one exogenous shock and advances the economy by one tick, `act` does the same
with decisions from outside and on threads lent by the caller through `Workers`,
`enact` changes the government's policy, `snapshot` captures
a canonical continuation, and `restore` validates and resumes one. The order
of operations is part of the model; see `ARCHITECTURE.md`.

```rust
use sugarscape_engine::{Config, Simulation};

let config = Config { seed: 42, agents: 400, ..Config::default() };
let mut world = Simulation::new(config)?;
for _ in 0..100 {
    world.step(0)?; // 0: no sugar destroyed by a shock
}
let copy = Simulation::restore(&world.snapshot())?;
assert_eq!(copy.fingerprint(), world.fingerprint());
# Ok::<(), sugarscape_engine::Error>(())
```

`step` returns the tick's `Flows`, and `sugarscape-metrics` turns a world and its flows into
statistics.

The engine reads no clock, disk, environment, or ambient randomness, and starts
no thread. Neither the number nor the timing of lent threads reaches a result. It emits
tracing spans but installs no subscriber: `step`, `snapshot`, `fingerprint`,
and `restore` at debug, and the phases `renew`, `propose`, `employ`, `claim`,
`settle`, `bequeath`, `trade`, `breed`, `exchange`, `reckon`, `found`, `govern`,
and `audit` at trace.

Every tick recounts all goods, capital, money, and debt, by who holds them, and
panics if any account does not reconcile with the recorded flows. Limits on
`Config` keep that arithmetic inside `u64`; a world refuses to step past `Config::TICKS_MAX`.
