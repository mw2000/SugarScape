# sugarscape-view

Paints a running world as pixels, for people to watch it. `Frame::paint` reads a
`Simulation` through its public accessors and nothing else, so looking at a world
cannot change its history. The browser view in [`crates/web`](../web) and the
`rgb_array` render mode of every Python environment draw the same frames.

Each cell is a square of `scale` pixels. Land goes from dark soil to gold with
sugar and to rose with spice, in proportion to the peak capacity. Each agent is
a dot colored by its rank in goods held among the living, blue for the poorest
through cyan to white for the richest, and one followed agent is red.

The arithmetic is in integers, so a frame is the same on every machine.
