//! The order charts are taken in: the largest lightmap first, so the longest denoise is never the
//! one a bake is left waiting on. The order changes no byte: a texel's samples are its own.

use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;

use super::super::progress::BakeProgress;
use super::ASSEMBLE_ALONE;

/// Chart indices by their lightmaps' edges, largest first; ties keep chart order.
pub(in crate::lightmap) fn largest_first(sizes: &[u32]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..sizes.len()).collect();
    order.sort_by_key(|&c| std::cmp::Reverse(sizes[c]));
    order
}

/// `finish` each chart of `sizes` on `threads` workers, largest first, but past
/// [`ASSEMBLE_ALONE`] only one at a time while a smaller chart waits: a second would hold its
/// worker on the first's lock. `None` once cancelled with charts left.
pub(in crate::lightmap) fn finish_charts(
    sizes: &[u32],
    threads: usize,
    progress: &BakeProgress,
    finish: impl Fn(usize) + Sync,
) -> Option<()> {
    let alone = |c: usize| u64::from(sizes[c]).pow(2) > ASSEMBLE_ALONE;
    // The charts waiting, and how many large ones are being finished.
    let queue = Mutex::new((VecDeque::from(largest_first(sizes)), 0));
    let take = || {
        let mut q = lock(&queue);
        let at = match q.1 {
            0 => 0,
            _ => q.0.iter().position(|&c| !alone(c)).unwrap_or(0),
        };
        let c = q.0.remove(at)?;
        q.1 += usize::from(alone(c));
        Some(c)
    };
    let work = || {
        while !progress.is_cancelled() {
            let Some(c) = take() else {
                return;
            };
            finish(c);
            lock(&queue).1 -= usize::from(alone(c));
        }
    };
    thread::scope(|scope| {
        for _ in 1..threads.clamp(1, sizes.len().max(1)) {
            scope.spawn(work);
        }
        work();
    });
    let left = lock(&queue).0.len();
    (left == 0).then_some(())
}

fn lock<V>(m: &Mutex<V>) -> MutexGuard<'_, V> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}
