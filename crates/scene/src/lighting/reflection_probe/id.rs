//! Which probe this is, across index shifts: the renderer's realtime cubes follow it.

use std::sync::atomic::{AtomicU64, Ordering};

static NEXT: AtomicU64 = AtomicU64::new(1);

/// Never saved: a load mints it, and a clone (so Play and Stop) keeps it. An identity, not a
/// value, so it never makes two probes differ.
#[derive(Clone, Copy, Debug, Eq)]
pub struct ProbeId(u64);

impl ProbeId {
    pub fn get(self) -> u64 {
        self.0
    }
}

impl Default for ProbeId {
    fn default() -> Self {
        ProbeId(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

impl PartialEq for ProbeId {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}
