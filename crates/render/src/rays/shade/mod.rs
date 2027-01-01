//! What a ray's hit reads to be shaded (`rt/shade.wgsl`, group [`SHADE`]), which SSR's *Mixed*
//! rays and the surface cache's share.

mod array;
mod maps;
mod pass;
mod probes;

pub(crate) use pass::ShadePasses;

use super::Taken;
use crate::gpu::bind_entry as entry;
use crate::gpu::kept::Kept;
use crate::gpu::ops::CountedDevice as _;
use crate::Renderer;
use rusty_scene::{Scene, SceneId};

/// `rt::shade`'s bind group index.
pub(crate) const SHADE: u32 = 2;

type ShadeKey = ([wgpu::Buffer; 5], [wgpu::TextureView; 5]);

/// Kept for the scene that traces (`owner`) across renders that do not (the editor's Inspector
/// preview renders a second scene each frame); freed when the owner stops tracing or leaves
/// the retained scenes.
#[derive(Default)]
pub(crate) struct RayShade {
    tree: Option<Taken>,
    owner: Option<SceneId>,
    maps: Option<maps::HitMaps>,
    probes: Option<probes::HitProbes>,
    shade: Kept<ShadeKey, wgpu::BindGroup>,
    /// For the tests: map arrays built from nothing, gathers, layers packed, the statics' and the
    /// moving objects' probe blends computed.
    #[cfg(test)]
    maps_builds: u32,
    #[cfg(test)]
    maps_gathered: u32,
    #[cfg(test)]
    layers_packed: usize,
    #[cfg(test)]
    probe_builds: u32,
    #[cfg(test)]
    moving_probe_builds: u32,
}

impl RayShade {
    pub(crate) fn traces(&self) -> bool {
        self.tree.is_some()
    }

    fn taken(&self, movers: bool) -> Option<Taken> {
        let mut tree = self.tree.clone()?;
        if !movers {
            tree.group = tree.statics.clone();
        }
        Some(tree)
    }

    fn free(&mut self) {
        self.owner = None;
        self.maps = None;
        self.probes = None;
        self.shade = Kept::default();
    }
}

impl Renderer {
    /// Before any pass records. `movers`: a mask; `kept`: not freed.
    pub(crate) fn begin_ray_shade(
        &mut self,
        scene: &Scene,
        (wanted, kept): (bool, bool),
        movers: Option<u32>,
    ) {
        self.ray_shade.tree = None;
        let owner = self.ray_shade.owner;
        let owner_gone = owner.is_some_and(|id| self.retained.scene(id).is_none());
        if !wanted {
            if (owner == Some(scene.id()) && !kept) || owner_gone {
                self.ray_shade.free();
            }
            return;
        }
        self.ray_shade.owner = Some(scene.id());
        self.ray_shade.tree = self.take_rays(scene, movers);
        if self.ray_shade.tree.is_some() {
            self.refresh_ray_maps(scene);
        }
    }

    /// Without movers.
    pub(crate) fn shaded_statics(&self) -> Option<(wgpu::BindGroup, super::Path)> {
        let tree = self.ray_shade.tree.as_ref()?;
        Some((tree.statics.clone(), tree.path))
    }

    pub(crate) fn holds_ray_shade(&self) -> bool {
        self.ray_shade.tree.is_some() || self.ray_shade.maps.is_some()
    }

    pub(crate) fn end_ray_shade(&mut self) {
        self.ray_shade.tree = None;
        self.release_rays();
    }

    /// `None` when nothing traces. [`Taken::group`] walks `movers` only if asked.
    pub(crate) fn ray_groups(&mut self, movers: bool) -> Option<(Taken, wgpu::BindGroup)> {
        let tree = self.ray_shade.taken(movers)?;
        let blends = self.ray_probe_blends(self.ray_shade.owner?)?;
        let maps = self.ray_shade.maps.as_ref()?;
        let (objects, materials) = self.draw_buffers.shade_buffers();
        let lightmaps = self.lightmaps.binding();
        let own = || self.sky_reflection.view(self.skybox_texture.as_deref());
        let sky = self.sky_fade.view().unwrap_or_else(own);
        let key = (
            [
                self.lighting_buffer.clone(),
                objects.clone(),
                materials.clone(),
                maps.layers.clone(),
                blends,
            ],
            [
                lightmaps.pages.clone(),
                lightmaps.masks.clone(),
                maps.view.clone(),
                sky.clone(),
                self.reflection_probes.view.clone(),
            ],
        );
        let layout = &self.post_passes.ray_shade.layout;
        let device = &self.device;
        let shade = self.ray_shade.shade.get(key.clone(), || {
            let ([lighting, objects, materials, layers, blends], views) = &key;
            let [pages, masks, hit_maps, sky, probes] = views;
            let view = |v| wgpu::BindingResource::TextureView(v);
            let sampler = |s| wgpu::BindingResource::Sampler(s);
            device.counted_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Ray Shade"),
                layout,
                entries: &[
                    entry(0, lighting.as_entire_binding()),
                    entry(1, objects.as_entire_binding()),
                    entry(2, materials.as_entire_binding()),
                    entry(3, view(pages)),
                    entry(4, view(masks)),
                    entry(5, sampler(&maps.clamp)),
                    entry(6, view(hit_maps)),
                    entry(7, layers.as_entire_binding()),
                    entry(8, sampler(&maps.repeat)),
                    entry(10, view(sky)),
                    entry(11, view(probes)),
                    entry(12, blends.as_entire_binding()),
                ],
            })
        });
        Some((tree, shade.clone()))
    }
}

#[cfg(test)]
impl Renderer {
    pub(crate) fn ray_maps_builds(&self) -> u32 {
        self.ray_shade.maps_builds
    }

    pub(crate) fn ray_maps_gathered(&self) -> u32 {
        self.ray_shade.maps_gathered
    }

    pub(crate) fn ray_probe_builds(&self) -> u32 {
        self.ray_shade.probe_builds
    }

    pub(crate) fn ray_moving_probe_builds(&self) -> u32 {
        self.ray_shade.moving_probe_builds
    }

    pub(crate) fn ray_layers_packed(&self) -> usize {
        self.ray_shade.layers_packed
    }

    pub(crate) fn ray_array_layers(&self) -> Option<u32> {
        self.ray_shade.maps.as_ref().map(|m| m.layers())
    }
}
