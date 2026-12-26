use std::num::NonZeroUsize;
use std::sync::atomic::{AtomicUsize, Ordering};

use sugarscape_engine::Workers;

/// Threads for one world. They start and end with each piece of work, which takes some tens of
/// microseconds, so small pieces stay on the calling thread.
#[derive(Clone, Copy, Debug)]
pub struct Threads(pub NonZeroUsize);

impl Threads {
    /// Fewest items worth a thread of their own.
    const ITEMS_MIN: usize = 1 << 11;
}

impl Workers for Threads {
    fn parts(&self, items: usize) -> usize {
        self.0.get().min(items / Self::ITEMS_MIN).max(1)
    }

    fn run(&self, parts: usize, work: &(dyn Fn(usize) + Sync)) {
        let next = AtomicUsize::new(0);
        let help = || {
            while let Some(part) = Some(next.fetch_add(1, Ordering::Relaxed)).filter(|&p| p < parts)
            {
                work(part);
            }
        };
        std::thread::scope(|scope| {
            for _ in 1..parts.min(self.0.get()) {
                scope.spawn(help);
            }
            help();
        });
    }
}
