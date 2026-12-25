# sugarscape-learning

Lets a policy outside the engine play many worlds at once. A `Batch` holds
worlds with the same rules and different seeds. Each tick it lays out what the
acting agents see as one flat table, takes one action per row, and returns one
reward per row. Rows are in order of world, then identity; births add rows and
deaths remove them. Nothing here knows Python or a training framework.

**Observations.** `Layout` picks blocks of columns, in this order:

- `own`: ln(1 + sugar), ln(1 + spice), both metabolisms, vision, the share of
  life lived, the ticks left over 100, ln(1 + cash), ln(1 + income since the last
  assessment).
- `sight`: for home and then for each path, sugar and spice on the cell over the
  peak capacity, and 1 if it is free, -1 if occupied, 0 if out of sight.
- `public`: ln(1 + price) of sugar and spice in the last tick; the sales, wealth, and
  estate tax rates; the marginal income tax rate at the agent's income;
  ln(1 + money paid out per person at the last assessment); the share of the assessment period elapsed.

An agent sees along four rays up to its own vision, and nothing else of the
map. It knows its own lifespan, which is an assumption.

**Actions.** A path, a weight of money, and a markup on sales (see `Action`), or any
part of these. The
mask marks the open paths. A closed path means staying home, so a policy that
ignores the mask is still legal; the engine itself refuses such an action.

**Rewards.** `Survival` is one per tick alive. `Utility` is the logarithm of
welfare per tick alive, never negative, so its sum is lifetime utility.
`Wealth` is the change in goods held; dying loses them all. An agent that dies
gets zero from the first two.

**Governments.** `advance` runs the built-in rule for several ticks, `enact`
changes a policy between them. `indicators` describe a world for a planner, and
`objectives` score it by several welfare criteria, divided by the number of
founders so that nobody gains from deaths. Which to maximize is the caller's
choice.

Worlds can be spread over threads. They share nothing, so the number of threads
does not affect any result.
