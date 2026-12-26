# sugarscape-fuzz

Seeded mutation fuzzing of every untrusted input, on stable Rust. Each case
attacks six targets:

- configurations with settings at arithmetic boundaries,
- agents' actions with paths and terms of trade at the boundaries,
- snapshots with flipped, boundary-valued, missing, or extra bytes, most of
  them resealed with a valid checksum so the damage reaches the state checks,
- experiment files with spliced and corrupted text,
- settings of the book's sugarscape at their limits, which must be accepted
  exactly when they are within them,
- calibration files the same way, which read the data file beside them.

An input must be refused with an error or behave like a valid one: an accepted
configuration simulates, and an accepted snapshot is canonical and continues.

```text
cargo run --release -p sugarscape-fuzz -- 1 100000     # seeds 1 to 100000
```

Failures are saved and reproduced as in `sugarscape-dst`. The mutator is not
guided by coverage.
