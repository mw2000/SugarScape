use std::ops::Range;
use std::sync::OnceLock;

/// Threads that a caller lends to a tick.
///
/// The engine starts none itself. It hands out only work that reads one image of the world, and
/// puts the parts together in order, so neither their number nor their timing reaches a result.
pub trait Workers: Sync {
    /// Into how many parts to cut a number of items, at least one. A thread costs more to start
    /// than a few items take.
    fn parts(&self, items: usize) -> usize;

    /// Call `work` once with every number below `parts`, and return when all calls have.
    fn run(&self, parts: usize, work: &(dyn Fn(usize) + Sync));
}

/// The calling thread.
#[derive(Clone, Copy, Debug)]
pub struct Alone;

impl Workers for Alone {
    fn parts(&self, _: usize) -> usize {
        1
    }

    fn run(&self, parts: usize, work: &(dyn Fn(usize) + Sync)) {
        (0..parts).for_each(work);
    }
}

/// Cut a range of items into consecutive parts, and collect the results in order.
pub(crate) fn split<T: Send + Sync>(
    workers: &dyn Workers,
    items: usize,
    work: impl Fn(Range<usize>) -> T + Sync,
) -> impl Iterator<Item = T> {
    let parts = workers.parts(items);
    let results: Vec<OnceLock<T>> = (0..parts).map(|_| OnceLock::new()).collect();
    workers.run(parts, &|part| {
        let range = items * part / parts..items * (part + 1) / parts;
        assert!(results[part].set(work(range)).is_ok(), "a part ran twice");
    });
    results.into_iter().map(|result| result.into_inner().expect("every part ran"))
}
