//! What a light keeps from one frame to the next.

use super::alloc::cells;
use super::slots::{Kept, KEEP_FRAMES};

#[derive(Debug)]
pub(super) struct Slot {
    /// One per face; empty once another light took them. The size is kept, so a light that
    /// comes back asks for no more than it had.
    pub origins: Vec<[u32; 2]>,
    pub size: u32,
    /// The size the hysteresis settled on, before the budget halved it.
    pub settled: u32,
    pub seen: u64,
    pub off_band: u32,
    /// The last frame the lights in view left it no room to grow, in an atlas of this size or
    /// a larger one.
    pub cramped: Option<u64>,
}

impl Slot {
    pub(super) fn new(origins: Vec<[u32; 2]>, k: &Kept, now: u64) -> Self {
        Self {
            origins,
            size: k.size,
            settled: k.settled,
            seen: now,
            off_band: 0,
            cramped: Some(now),
        }
    }

    pub(super) fn cells(&self) -> u32 {
        self.origins.len() as u32 * cells(self.size)
    }

    pub(super) fn may_grow(&self, now: u64) -> bool {
        self.cramped.is_none_or(|last| now - last > KEEP_FRAMES)
    }

    pub(super) fn evicted(&self) -> bool {
        self.origins.is_empty()
    }

    /// False once the light changed its type, so its size says nothing.
    pub(super) fn fits(&self, faces: u32) -> bool {
        self.evicted() || self.origins.len() as u32 == faces
    }
}
