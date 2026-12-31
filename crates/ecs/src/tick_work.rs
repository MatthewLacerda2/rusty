//! What the sim made over one tick, counted where it is made, so work redone though nothing
//! moved shows (`Debug.Stats`, `tests/gpu/stills/`). It belongs to the World being ticked and
//! is observation only: never saved, never in a replay, and nothing in the sim reads it.

use crate::World;

/// The counts of one tick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TickWork {
    pub poses_sampled: u32,
    pub skin_palettes_built: u32,
    pub ui_layouts_computed: u32,
}

impl TickWork {
    pub fn pairs(&self) -> [(&'static str, u64); 3] {
        [
            ("poses_sampled", self.poses_sampled.into()),
            ("skin_palettes_built", self.skin_palettes_built.into()),
            ("ui_layouts_computed", self.ui_layouts_computed.into()),
        ]
    }
}

impl World {
    /// Since the last [`Self::start_tick_work`].
    pub fn tick_work(&self) -> TickWork {
        self.tick_work.get()
    }

    /// Whatever was made outside a tick (an edit frame, a load, a draw) is on no tick.
    pub fn start_tick_work(&self) {
        self.tick_work.set(TickWork::default());
    }

    pub fn count_tick_work(&self, add: impl FnOnce(&mut TickWork)) {
        let mut work = self.tick_work.get();
        add(&mut work);
        self.tick_work.set(work);
    }
}
