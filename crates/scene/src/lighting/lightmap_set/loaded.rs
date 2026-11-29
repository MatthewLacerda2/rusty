//! A loaded scene's lightmaps joining and leaving the World's set.

use std::collections::BTreeSet;

use super::LightmapSet;
use crate::runtime::membership::Member;
use crate::Scene;

/// The `"Single"` scene's handle, which holds the set before any additive load.
const SINGLE: u32 = 0;

impl Scene {
    /// `incoming`'s ids are the World's already. Returns the shadowmask clashes it settled,
    /// `(later, earlier)`, for a warning.
    pub fn join_lightmaps(&mut self, handle: u32, incoming: LightmapSet) -> Vec<(u32, u32)> {
        let lights: BTreeSet<u32> = incoming.channels.keys().copied().collect();
        // A set of one part is the one other loaded scene's: the "Single" one, or the one an
        // unload or a bake left.
        let handles = self.loaded.handles();
        let own = handles.into_iter().find(|&h| h != handle).unwrap_or(SINGLE);
        self.lightmaps.join(own, incoming, handle);
        self.settle_mask_clashes(&lights)
    }

    pub(crate) fn leave_lightmaps(&mut self, handle: u32) {
        let ids = self.world.ids().iter().copied();
        let of = |id: &u32| self.member_of(*id) == Some(Member::Scene(Some(handle)));
        let members: BTreeSet<u32> = ids.filter(of).collect();
        self.lightmaps.leave(handle, &members);
    }

    /// `handle`'s own lightmaps, as its file holds them.
    pub fn scene_lightmaps(&self, handle: Option<u32>) -> LightmapSet {
        let Some(handle) = handle else {
            let mut own = self.lightmaps.saved().clone();
            own.channels.append(&mut own.clashed);
            return own;
        };
        let of = |id: u32| self.member_of(id) == Some(Member::Scene(Some(handle)));
        self.lightmaps.part(handle, of)
    }
}

#[cfg(test)]
#[path = "loaded_tests.rs"]
mod tests;
