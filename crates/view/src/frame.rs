use sugarscape_engine::{Agent, Simulation};

/// Red, green, and blue.
type Color = [u8; 3];

/// One picture of a world, read from its state and never written to it.
///
/// Every cell is a square of `scale` pixels. Land is dark where it is bare, gold with sugar, and
/// rose with spice, in proportion to the peak capacity. Every living agent is a dot whose color
/// gives its rank by goods held among the living: blue for the poorest, through cyan, to white
/// for the richest. Agents who hold as much as each other share the color of their middle rank.
/// The focus is red.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    /// Pixels per row.
    pub width: u32,
    /// Rows of pixels.
    pub height: u32,
    /// Red, green, and blue of every pixel, rows from the top, each from the left.
    pub pixels: Vec<u8>,
}

impl Frame {
    /// Largest square per cell.
    pub const SCALE_MAX: u32 = 32;
    /// Bare land.
    pub const SOIL: Color = [26, 24, 22];
    /// Land at peak capacity of sugar.
    pub const SUGAR: Color = [238, 186, 64];
    /// Land at peak capacity of spice.
    pub const SPICE: Color = [214, 84, 118];
    /// The poorest, the middle, and the richest of the living.
    pub const RANKS: [Color; 3] = [[56, 96, 255], [64, 214, 240], [255, 255, 255]];
    /// The agent being followed.
    pub const FOCUS: Color = [255, 48, 48];
    /// Edge of a dot.
    pub const OUTLINE: Color = [10, 10, 16];

    /// Paint a world with `scale` pixels per cell, at most `SCALE_MAX`. The agent with the identity
    /// `focus`, if it lives, is red.
    ///
    /// # Panics
    ///
    /// Panics if `scale` is zero or above `SCALE_MAX`.
    #[must_use]
    pub fn paint(simulation: &Simulation, scale: u32, focus: Option<u32>) -> Self {
        assert!((1..=Self::SCALE_MAX).contains(&scale), "scale out of range");
        let config = simulation.config();
        let (columns, rows) = (config.width, config.height);
        let (width, height) = (columns * scale, rows * scale);
        let mut frame =
            Self { width, height, pixels: vec![0; 3 * width as usize * height as usize] };
        let [sugar, spice] = simulation.land();
        let peak = config.capacity;
        for cell in 0..columns * rows {
            let index = cell as usize;
            let bare = Self::SOIL;
            let sweet = mix(bare, Self::SUGAR, sugar[index], peak);
            let color = mix(sweet, Self::SPICE, spice.get(index).copied().unwrap_or(0), peak);
            frame.square(cell % columns, cell / columns, scale, |_, _| Some(color));
        }
        let mut holdings: Vec<u64> = simulation.agents().iter().map(held).collect();
        holdings.sort_unstable();
        let last = holdings.len().saturating_sub(1) as u64;
        for agent in simulation.agents() {
            let own = held(agent);
            let below = holdings.partition_point(|&other| other < own) as u64;
            let up_to = holdings.partition_point(|&other| other <= own) as u64;
            // Twice the middle rank of everyone who holds as much.
            let middle = below + up_to - 1;
            let color = if Some(agent.id) == focus { Self::FOCUS } else { rank(middle, 2 * last) };
            let (x, y) = (agent.position % columns, agent.position / columns);
            frame.square(x, y, scale, |dx, dy| dot(dx, dy, scale, color));
        }
        frame
    }

    /// Paint the pixels of one cell that `color` gives a color, by their place in the cell.
    fn square(&mut self, x: u32, y: u32, scale: u32, color: impl Fn(u32, u32) -> Option<Color>) {
        for dy in 0..scale {
            let row = (y * scale + dy) as usize * self.width as usize;
            for dx in 0..scale {
                if let Some(color) = color(dx, dy) {
                    let at = 3 * (row + (x * scale + dx) as usize);
                    self.pixels[at..at + 3].copy_from_slice(&color);
                }
            }
        }
    }
}

/// Goods held, as the statistics count them: sugar and spice together.
fn held(agent: &Agent) -> u64 {
    agent.wealth.iter().sum()
}

/// From `from` toward `to` by `part` of `whole`.
fn mix(from: Color, to: Color, part: u32, whole: u32) -> Color {
    let (part, whole) = (part.min(whole), whole.max(1));
    std::array::from_fn(|channel| {
        let (from, to) = (u32::from(from[channel]), u32::from(to[channel]));
        let mixed = (from * (whole - part) + to * part) / whole;
        u8::try_from(mixed).expect("between two channels")
    })
}

/// Color of the rank `place` among ranks from zero to `last`, the richest. Someone alone is in
/// the middle.
fn rank(place: u64, last: u64) -> Color {
    let [poor, middle, rich] = Frame::RANKS;
    let step = (place * 512)
        .checked_div(last)
        .map_or(256, |step| u32::try_from(step).expect("at most 512"));
    if step < 256 { mix(poor, middle, step, 256) } else { mix(middle, rich, step - 256, 256) }
}

/// A dot filling four fifths of the cell, with a dark edge once there is room for one. Small
/// cells are filled.
fn dot(dx: u32, dy: u32, scale: u32, color: Color) -> Option<Color> {
    if scale < 4 {
        return Some(color);
    }
    // Twice the offset of the pixel's center from the cell's, so that it is whole.
    let offset = |d: u32| i64::from(2 * d + 1) - i64::from(scale);
    let distance = offset(dx).pow(2) + offset(dy).pow(2);
    // Within r pixels of the center when distance <= 4 * r * r, here with r = 2 * scale / 5.
    let outer = i64::from(4 * scale * scale) * 4 / 25;
    let inner = (i64::from(4 * scale) / 5 - 2).pow(2);
    if distance <= inner {
        Some(color)
    } else if distance <= outer {
        Some(Frame::OUTLINE)
    } else {
        None
    }
}
