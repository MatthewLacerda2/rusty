//! The sun's maps and the lamps' atlas are stand-ins of one texel until a scene
//! needs them, then kept until it is replaced: a light that flashes never makes them twice.

mod lamps;

use super::cascades::MAX_CASCADES;
use super::ShadowRenderer;
use crate::clusters::PREVIEWS_UNBAKED;
use crate::gpu::commands::Commands;
use crate::gpu::textures::compressed::gpu_bytes;
use crate::Renderer;
use rusty_components::{LightComponent, LightType};
use rusty_core::settings::quality::ShadowQuality;
use rusty_scene::light_mode::drawn_mode;
use rusty_scene::lighting::lightmap_set::LightmapSet;
use rusty_scene::serialize::SceneData;
use rusty_scene::{Camera, Scene};

/// Side, layers.
pub(super) const STAND_IN: [u32; 2] = [1, 1];

/// The maps a scene's lights may draw into, hidden lights included, as a muzzle flash is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Casting {
    pub sun: bool,
    pub lamps: bool,
}

impl Casting {
    pub(crate) fn of_document(data: &SceneData) -> Self {
        let lights = data.entities.iter();
        lights
            .filter_map(|e| Some((e.id, e.light.as_ref()?)))
            .fold(Self::default(), |all, (id, light)| {
                all.with(&data.lightmaps, id, light)
            })
    }

    fn of_scene(scene: &Scene) -> Self {
        let ids = scene.world.ids_with_light().into_iter();
        ids.fold(Self::default(), |all, id| match scene.world.light(id) {
            Some(light) => all.with(&scene.lightmaps, id, &light),
            None => all,
        })
    }

    pub(crate) fn any(self) -> bool {
        self.sun || self.lamps
    }

    fn with(mut self, lightmaps: &LightmapSet, id: u32, light: &LightComponent) -> Self {
        if drawn_mode(lightmaps, id, light, PREVIEWS_UNBAKED).renders_live(false) {
            match light.light_type {
                LightType::Directional => self.sun = true,
                LightType::Point | LightType::Spotlight | LightType::Area => {
                    self.lamps |= light.cast_shadows;
                }
                LightType::Ambient => {}
            }
        }
        self
    }
}

impl ShadowRenderer {
    pub(crate) fn made(&self) -> Casting {
        Casting {
            sun: self.active_texture.width() != STAND_IN[0],
            lamps: self.atlas.is_made(),
        }
    }

    /// Of the sun's maps and of the lamps' atlas; 0 for a stand-in.
    pub(crate) fn map_bytes(&self) -> [u64; 2] {
        let made = self.made();
        let sun = gpu_bytes(&self.static_texture) + gpu_bytes(&self.active_texture);
        let lamps = self.atlas.size().bytes();
        [
            if made.sun { sun } else { 0 },
            if made.lamps { lamps } else { 0 },
        ]
    }

    pub(crate) fn views(&self) -> [wgpu::TextureView; 2] {
        [self.active_view.clone(), self.atlas.view.clone()]
    }

    /// Let go with the shadows off.
    fn fit_maps(&mut self, quality: &ShadowQuality) {
        self.cascade_size = quality.sun_resolution;
        self.hold_cascades(quality.active && self.made().sun);
        if !quality.active {
            self.atlas.hold(false);
        }
    }

    pub(super) fn hold_cascades(&mut self, made: bool) {
        let size = match made {
            true => [self.cascade_size, MAX_CASCADES as u32],
            false => STAND_IN,
        };
        if self.active_texture.width() == size[0] {
            return;
        }
        let new = Self::create_depth_textures(&self.device, size);
        (self.static_texture, self.active_texture) = (new.static_texture, new.active_texture);
        (self.static_layers, self.active_layers) = (new.static_layers, new.active_layers);
        self.active_view = new.active_view;
        self.static_cache = [None; MAX_CASCADES];
    }
}

impl Renderer {
    /// A bake's follows no preset.
    pub(crate) fn shadow_quality(&self) -> ShadowQuality {
        match self.capture.static_only {
            true => ShadowQuality {
                lamp_distance: f32::INFINITY,
                ..ShadowQuality::default()
            },
            false => self.quality.shadows,
        }
    }

    /// To the preset and the lamps each frame, to what a scene casts on its first. Gives the
    /// staged lights' ids.
    pub(crate) fn settle_shadow_maps(
        &mut self,
        commands: &mut Commands,
        scene: &Scene,
        (camera, capture): (&Camera, bool),
    ) -> Vec<u32> {
        let aside = self.is_aside();
        let quality = self.shadow_quality();
        let shadows = &mut self.shadow_renderer;
        shadows.fit_maps(&quality);
        let another = !aside && shadows.settled.replace(scene.id()) != Some(scene.id());
        let casting = match another && quality.active {
            true => Casting::of_scene(scene),
            false => Casting::default(),
        };
        if another {
            shadows.hold_cascades(casting.sun);
            shadows.atlas.fit.begin();
            if !casting.lamps {
                shadows.atlas.hold(false);
            }
        }
        let ids = match self.capture.static_only {
            true => Vec::new(),
            false => super::local_light_ids(scene, false),
        };
        self.size_lamp_atlas(commands, scene, (camera, capture), &quality, &ids);
        if casting.lamps {
            self.shadow_renderer.atlas.hold(true);
        }
        ids
    }

    pub(crate) fn warm_shadow_maps(&mut self, casting: Casting) {
        let quality = self.shadow_quality();
        self.shadow_renderer.fit_maps(&quality);
        let casting = Some(casting).filter(|_| quality.active).unwrap_or_default();
        if casting.sun {
            self.shadow_renderer.hold_cascades(true);
        }
        if casting.lamps {
            self.shadow_renderer.atlas.hold(true);
        }
        self.bind_shadow_maps();
    }

    pub(crate) fn bind_shadow_maps(&mut self) {
        let views = self.shadow_renderer.views();
        if self.shadow_renderer.bound == views {
            return;
        }
        self.shadow_renderer.bound = views;
        self.shadow_bind_group = crate::gpu::bind_layouts::create_shadow_bind_group(
            &self.device,
            &self.shadow_layout,
            &self.shadow_uniform_buffer,
            &self.shadow_renderer,
            &self.ssao.no_ao,
            self.opaque_copy.fallback(),
        );
    }
}

#[cfg(test)]
mod gpu_tests;
#[cfg(test)]
mod held_gpu_tests;
#[cfg(test)]
mod load_gpu_tests;
#[cfg(test)]
mod quality_gpu_tests;
