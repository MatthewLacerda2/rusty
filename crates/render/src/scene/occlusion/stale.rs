use rusty_scene::SceneId;

use super::pvs::ScenePvs;
use super::OcclusionBinding;
use crate::{Renderer, StaleOcclusion};

impl OcclusionBinding {
    /// Summed over every loaded scene's PVS.
    pub(super) fn stale(&self) -> Option<StaleOcclusion> {
        let each = self.sets.iter().filter_map(ScenePvs::stale);
        each.reduce(|a, b| StaleOcclusion {
            changed: a.changed + b.changed,
            occluders: a.occluders + b.occluders,
        })
    }
}

impl Renderer {
    /// What of scene `id`'s baked PVSes no longer matched at its last extract;
    /// `None` when it was never extracted, has no PVS, or all of it matched.
    pub fn stale_occlusion(&self, id: SceneId) -> Option<StaleOcclusion> {
        self.retained.scene(id)?.occlusion.stale()
    }
}
