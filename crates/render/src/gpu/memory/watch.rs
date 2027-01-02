use std::time::{Duration, Instant};

use rusty_core::frame_stats::{CardMemory, VideoMemory};
use rusty_gpu::card;

/// Between two readings of the card.
const EVERY: Duration = Duration::from_secs(1);

/// The lamps' atlas may take one part in this many of what is free beside what it holds.
const SPARES: u64 = 4;

pub(crate) type Reader = fn(&wgpu::Device) -> Option<CardMemory>;

pub(crate) struct MemoryWatch {
    /// Whether someone reads the stats: only then is what a part wants worked out.
    pub(super) asked: bool,
    pub(super) read_at: Option<Instant>,
    pub(super) card: Option<CardMemory>,
    pub(super) reader: Reader,
    /// Off, the atlas is as on a card that cannot say, so a frame drawn twice is the same.
    pub(super) fits: bool,
    /// What the lamps' atlas held when the card was read.
    pub(super) atlas: u64,
    /// The hardware's ray structures, as the allocator says; read with the card while asked.
    pub(super) structures: u64,
    pub(super) table: Option<VideoMemory>,
}

impl MemoryWatch {
    pub(crate) fn new(device: &wgpu::Device, fits: bool) -> Self {
        Self {
            asked: false,
            read_at: Some(Instant::now()),
            card: card::of_device(device),
            reader: card::of_device,
            fits,
            atlas: 0,
            structures: 0,
            table: None,
        }
    }

    pub(super) fn due(&self, now: Instant) -> bool {
        (self.read_at).is_none_or(|at| now.saturating_duration_since(at) >= EVERY)
    }

    pub(crate) fn asked(&self) -> bool {
        self.asked
    }

    pub(crate) fn free(&self) -> Option<u64> {
        self.card?.free
    }

    /// Bytes the lamps' atlas may take.
    pub(crate) fn spare(&self) -> Option<u64> {
        let free = self.free().filter(|_| self.fits)?;
        Some(free.saturating_add(self.atlas) / SPARES)
    }

    /// Until an old atlas's memory is back, a reading counts both.
    pub(crate) fn put_off(&mut self, now: Instant) {
        self.read_at = Some(now);
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
