use super::sort::NEAREST;

/// The last starts 2.5 km out.
const BUCKETS: usize = 64;

/// A quarter octave off the float's bits: `log2` is most of the sort's cost.
pub(crate) fn coarse_bucket(depth: f32) -> u8 {
    let quarter = |depth: f32| depth.to_bits() >> 21;
    (quarter(depth.max(NEAREST)) - quarter(NEAREST)).min(BUCKETS as u32 - 1) as u8
}

/// A counting sort by [`coarse_bucket`]. Kept across frames: fresh pages cost more than it does.
#[derive(Default)]
pub(crate) struct NearestFirst<T> {
    given: Vec<T>,
    buckets: Vec<u8>,
    ordered: Vec<T>,
}

impl<T: Copy> NearestFirst<T> {
    pub(crate) fn push(&mut self, depth: f32, draw: T) {
        self.given.push(draw);
        self.buckets.push(coarse_bucket(depth));
    }

    /// Takes what was pushed.
    pub(crate) fn sorted(&mut self) -> &[T] {
        let mut starts = [0; BUCKETS + 1];
        for &bucket in &self.buckets {
            starts[bucket as usize + 1] += 1;
        }
        for at in 1..BUCKETS {
            starts[at] += starts[at - 1];
        }
        // Sized, not copied: the loop below writes every entry.
        if let Some(&any) = self.given.first() {
            self.ordered.resize(self.given.len(), any);
        } else {
            self.ordered.clear();
        }
        for (draw, bucket) in self.given.drain(..).zip(self.buckets.drain(..)) {
            let at = &mut starts[bucket as usize];
            self.ordered[*at] = draw;
            *at += 1;
        }
        &self.ordered
    }
}
