use glam::Mat4;

use super::draw::Meadow;
use crate::draw::batch::BatchKey;
use crate::lod::LodSelection;
use crate::passes::shadows::{slot_clip, CasterClip};
use crate::{Frustum, Renderer};
use rusty_scene::{Camera, Scene};

/// One field's shadow in the nearest cascade.
pub(crate) struct GrassCaster {
    pub model: Mat4,
    pub key: BatchKey,
    pub clip: Option<CasterClip>,
    /// Of clumps.
    pub cells: Vec<std::ops::Range<u32>>,
}

impl Renderer {
    /// Those of the camera's grass that cast, in the cascade `light_space` draws, which ends
    /// `split` metres off.
    pub(crate) fn grass_casters(
        &mut self,
        scene: &Scene,
        (cam, lod): (&Camera, &LodSelection),
        (light_space, split): (Mat4, f32),
    ) -> Vec<GrassCaster> {
        let frustum = Frustum::from_view_proj(light_space);
        let mut casters = Vec::new();
        for id in scene.world.ids_with_grass_renderer() {
            let grass = scene.world.grass_renderer(id).map(|g| g.sanitized());
            let Some(grass) = grass.filter(|g| g.cast_shadows) else {
                continue;
            };
            let near = (cam, lod, grass.draw_distance.min(split));
            let Some(meadow) = self.meadow(scene, (id, &grass), near) else {
                continue;
            };
            let material = grass.material.as_ref().and_then(|m| scene.materials.get(m));
            let Meadow { origin, key, .. } = meadow;
            casters.push(GrassCaster {
                model: Mat4::from_translation(origin),
                key,
                clip: material.and_then(|m| slot_clip(&self.surface_shaders, &key, m)),
                cells: meadow.standing((cam, &frustum)).collect(),
            });
        }
        casters.retain(|c| !c.cells.is_empty());
        casters
    }
}
