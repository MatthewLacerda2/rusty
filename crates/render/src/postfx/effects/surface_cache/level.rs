//! What a level sizes, and one taking another's place.

use super::passes::SurfaceCachePasses;
use super::targets::SurfaceCache;
use super::{A_RING, CELLS};
use rusty_core::settings::quality::SurfaceCacheQuality;

/// Where patches lie: in another, none has a place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Grid {
    /// Metres, the first ring's.
    pub cell: f32,
    pub rings: u32,
}

/// Metres along a cell.
const WIDEST: f32 = 4.0;
/// Of the way to a wall: what lies hard by it is on this side, and what is this far past it is
/// not, for a wall of 0.1 m seen across a [`WIDEST`] cell.
const HARD_BY: f64 = 1.005;
const PAST: f64 = 1.015;

impl Grid {
    pub fn of(quality: &SurfaceCacheQuality) -> Self {
        Self {
            cell: quality.patch_size,
            rings: quality.rings,
        }
    }

    pub fn size(self, ring: u32) -> f32 {
        self.cell * (1 << ring) as f32
    }

    pub fn reach(self) -> f32 {
        self.size(self.rings - 1) * (CELLS / 2) as f32
    }

    /// A cell has six sides.
    pub fn entries(self) -> u64 {
        u64::from(CELLS * CELLS * CELLS * 6 * self.rings)
    }

    pub fn capacity(self) -> u32 {
        #[cfg(test)]
        if let Some(pool) = POOL.get() {
            return pool;
        }
        // Larger patches cover a view with fewer.
        let share = (0.5 / self.cell).clamp(0.5, 1.0);
        (A_RING as f32 * share) as u32 * self.rings
    }

    pub fn walls(self) -> [f32; 2] {
        let slack = (WIDEST / self.size(self.rings - 1)).min(1.0);
        [HARD_BY, PAST].map(|at| (1.0 + (at - 1.0) * f64::from(slack)) as f32)
    }
}

#[cfg(test)]
thread_local! {
    pub(super) static POOL: std::cell::Cell<Option<u32>> = const { std::cell::Cell::new(None) };
}

/// Frames a new grid fills unseen: every pixel asks, and each patch is trusted.
pub(super) const HANDOVER: u32 = 96;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Beside {
    pub cell: f32,
    pub rings: u32,
    pub across: u32,
    pub intensity: f32,
}

impl SurfaceCache {
    /// What SSIL fits.
    pub(crate) fn beside(&self) -> Option<Beside> {
        self.due.map(|plan| Beside {
            cell: self.grid.cell,
            rings: self.grid.rings,
            across: CELLS,
            intensity: plan.intensity,
        })
    }

    /// This one lights the screen until another grid's is filled.
    pub(super) fn turn_to(
        &mut self,
        device: &wgpu::Device,
        passes: &SurfaceCachePasses,
        grid: Grid,
    ) {
        if grid == self.grid {
            self.next = None;
            return;
        }
        if self.next.as_ref().is_none_or(|next| next.grid != grid) {
            let next = SurfaceCache::new(device, passes, (self.key, grid));
            self.next = Some(Box::new(next));
        }
        let ready = |next: &mut Box<Self>| self.frame == 0 || next.frame >= HANDOVER;
        if let Some(next) = self.next.take_if(ready) {
            let counter = std::mem::take(&mut self.counter);
            *self = *next;
            self.counter = counter;
        }
    }
}

#[cfg(test)]
#[path = "level_tests.rs"]
mod tests;
