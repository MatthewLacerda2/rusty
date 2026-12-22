//! How many texels one submission sends, tuned by how long the last one kept the GPU.

use std::time::Duration;

use super::packing::{MAX_CHUNK, MIN_CHUNK, WORKGROUP};

/// What a chunk should last: on an RTX 2060 shorter ones slow the bake for few frames more.
const TARGET: Duration = Duration::from_millis(50);
/// Texels a GPU traces side by side: fewer last as long as their slowest one.
pub(super) const FULL: usize = 1 << 12;
/// Past it a chunk shrinks even under [`FULL`], far from a driver's watchdog (2 s on some).
const SLOW: Duration = Duration::from_millis(250);

/// The next submission's texels. It decides how soon light comes back, never what light.
#[derive(Clone, Copy, Debug)]
pub(super) struct Chunk {
    texels: usize,
}

impl Chunk {
    pub fn new(texels: usize) -> Self {
        Self {
            texels: texels.clamp(MIN_CHUNK, MAX_CHUNK),
        }
    }

    pub fn texels(self) -> usize {
        self.texels
    }

    /// A pass's last submission, smaller than the chunk, says little.
    pub fn took(&mut self, sent: usize, took: Duration) {
        if took > SLOW {
            self.texels = whole(sent / 2);
            return;
        }
        if sent < self.texels {
            return;
        }
        if sent < FULL {
            if took < SLOW / 2 {
                self.texels = whole(sent * 2);
            }
            return;
        }
        let scale = TARGET.as_secs_f64() / took.as_secs_f64().max(1e-6);
        let next = sent as f64 * scale.clamp(0.5, 2.0);
        self.texels = whole((next as usize).max(FULL));
    }
}

/// Whole workgroups the buffers hold.
fn whole(texels: usize) -> usize {
    let group = WORKGROUP as usize;
    (texels / group * group).clamp(MIN_CHUNK, MAX_CHUNK)
}

#[cfg(test)]
#[path = "chunk_tests.rs"]
mod tests;
