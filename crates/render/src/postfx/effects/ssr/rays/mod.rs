//! SSR's *Mixed* tracing (HDRP's): the march's misses traced against the scene and
//! merged into its hits (`postfx/ssr_rays.wgsl`), and the translucents' rays (`transparent`).
//! Nothing here exists under `RayMarching`.

mod maps;
mod pass;
mod probes;
mod targets;
pub(crate) mod transparent;

pub(crate) use pass::{trace_and_merge, RayGroups, RayPasses};
pub(crate) use targets::RayTargets;

use crate::gpu::bind_entry as entry;
use crate::gpu::kept::Kept;
use crate::gpu::ops::CountedDevice as _;
use crate::postfx::params::PostSource;
use crate::rays::Taken;
use crate::Renderer;
use rusty_components::SsrTracing;
use rusty_core::settings::GraphicsSettings;
use rusty_scene::{Camera, Scene, SceneId};

type ShadeKey = ([wgpu::Buffer; 5], [wgpu::TextureView; 5]);

/// What *Mixed* built, kept for the scene that traces (`owner`) across renders that do not
/// (the editor's Inspector preview renders a second scene each frame); freed when the owner
/// stops tracing or leaves the retained scenes.
#[derive(Default)]
pub(crate) struct SsrRays {
    tree: Option<Taken>,
    owner: Option<SceneId>,
    maps: Option<maps::HitMaps>,
    probes: Option<probes::HitProbes>,
    shade: Kept<ShadeKey, wgpu::BindGroup>,
    /// For the tests: map arrays built from nothing, layers packed, the statics' and the
    /// moving objects' probe blends computed.
    #[cfg(test)]
    maps_builds: u32,
    #[cfg(test)]
    layers_packed: usize,
    #[cfg(test)]
    probe_builds: u32,
    #[cfg(test)]
    moving_probe_builds: u32,
}

impl SsrRays {
    fn free(&mut self) {
        self.owner = None;
        self.maps = None;
        self.probes = None;
        self.shade = Kept::default();
    }
}

pub(crate) fn traces(post: PostSource, graphics: GraphicsSettings, full: bool) -> bool {
    let mixed = post
        .volume
        .is_some_and(|vc| vc.ssr.tracing == SsrTracing::Mixed);
    mixed && super::ssr_enabled(post, graphics, full)
}

fn dynamic_objects(post: PostSource, graphics: GraphicsSettings) -> bool {
    let ssr = post.volume.map(|vc| &vc.ssr);
    ssr.is_some_and(|ssr| super::march(ssr, graphics).trace_dynamic_objects)
}

impl Renderer {
    /// Before any pass records. Rays hit only movers `base` draws.
    pub(crate) fn begin_ssr_rays(
        &mut self,
        (scene, base): (&Scene, &Camera),
        post: PostSource,
        editor_mode: bool,
    ) {
        let graphics = self.graphics(editor_mode);
        self.ssr_rays.tree = None;
        let owner = self.ssr_rays.owner;
        let owner_gone = owner.is_some_and(|id| self.retained.scene(id).is_none());
        if !traces(post, graphics, true) {
            if owner == Some(scene.id()) || owner_gone {
                self.ssr_rays.free();
            }
            return;
        }
        self.ssr_rays.owner = Some(scene.id());
        let moving = dynamic_objects(post, graphics).then_some(base.culling_mask);
        self.ssr_rays.tree = self.take_rays(scene, moving);
        if self.ssr_rays.tree.is_some() {
            self.refresh_ray_maps(scene);
        }
    }

    pub(crate) fn end_ssr_rays(&mut self) {
        self.ssr_rays.tree = None;
        self.release_rays();
    }

    /// `None` under `RayMarching` or a refused tree.
    pub(crate) fn ssr_ray_groups(&mut self) -> Option<(Taken, wgpu::BindGroup)> {
        let tree = self.ssr_rays.tree.clone()?;
        let blends = self.ray_probe_blends(self.ssr_rays.owner?)?;
        let maps = self.ssr_rays.maps.as_ref()?;
        let (objects, materials) = self.draw_buffers.shade_buffers();
        let lightmaps = self.lightmaps.binding();
        let sky = self.sky_reflection.view(self.skybox_texture.as_deref());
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
        let layout = &self.post_passes.ssr.rays.shade;
        let device = &self.device;
        let shade = self.ssr_rays.shade.get(key.clone(), || {
            let ([lighting, objects, materials, layers, blends], views) = &key;
            let [pages, masks, hit_maps, sky, probes] = views;
            let view = |v| wgpu::BindingResource::TextureView(v);
            let sampler = |s| wgpu::BindingResource::Sampler(s);
            device.counted_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("SSR Rays Shade Bind Group"),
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
impl crate::postfx::PostFx {
    pub(crate) fn holds_transparent_rays(&self) -> bool {
        self.targets.get::<transparent::TransparentRays>().is_some()
    }
}

#[cfg(test)]
impl Renderer {
    pub(crate) fn holds_ssr_rays(&self) -> bool {
        self.ssr_rays.tree.is_some() || self.ssr_rays.maps.is_some()
    }

    pub(crate) fn ssr_maps_builds(&self) -> u32 {
        self.ssr_rays.maps_builds
    }

    pub(crate) fn ssr_probe_builds(&self) -> u32 {
        self.ssr_rays.probe_builds
    }

    pub(crate) fn ssr_moving_probe_builds(&self) -> u32 {
        self.ssr_rays.moving_probe_builds
    }

    pub(crate) fn ssr_layers_packed(&self) -> usize {
        self.ssr_rays.layers_packed
    }

    pub(crate) fn ssr_array_layers(&self) -> Option<u32> {
        self.ssr_rays.maps.as_ref().map(|m| m.layers())
    }
}
