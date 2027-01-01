//! The sky's reflection, as a fade between two skies drives it.

use std::rc::Rc;

use crate::{GpuTexture, Renderer};
use rusty_scene::Scene;

pub(crate) use rusty_ibl::sky_cube::*;

impl Renderer {
    /// Whether it fades; the renderer's own sky then waits.
    pub(crate) fn follow_sky_fade(&mut self, scene: &Scene) -> bool {
        let (rebind, skies) = self.sky_fade.follow(&self.device, scene);
        self.global_bind_group_dirty |= rebind;
        let Some(mut skies) = skies else {
            return false;
        };
        for (i, path) in skies.missing() {
            let made = (i, self.sky_texture(&path));
            let own = (&mut self.sky_reflection, &self.skybox_renderer);
            skies.make(&self.device, made, own);
        }
        let undrawn = self.sky_fade.settle(scene, skies);
        self.release_maps(scene, undrawn);
        true
    }

    fn sky_texture(&mut self, path: &str) -> Rc<GpuTexture> {
        let own = self.skybox_texture.clone();
        let own = own.filter(|_| !path.is_empty() && self.skybox_path == path);
        match (own, path.is_empty()) {
            (Some(own), _) => own,
            (None, true) => Rc::clone(&self.default_texture),
            (None, false) => self.load_panorama(path),
        }
    }

    fn release_maps(&mut self, scene: &Scene, undrawn: Vec<String>) {
        for path in undrawn {
            self.release_map(scene, &path);
        }
    }

    pub(crate) fn drop_faded_skies(&mut self, scene: &Scene) {
        let aside = self.is_aside();
        let undrawn = (self.sky_fade).end(scene, aside, &mut self.sky_reflection);
        self.release_maps(scene, undrawn);
    }

    pub(crate) fn mix_fading_skies(&mut self) {
        let gpu = ibl_gpu!(self);
        let baked = (self.sky_fade).mix(gpu, &self.sky_reflection, &self.sky_blend);
        self.frame_counters.sky_reflection_bakes += baked;
    }
}

#[cfg(test)]
mod fade_held_tests;
#[cfg(test)]
mod fade_tests;
#[cfg(test)]
mod gpu_tests;
#[cfg(test)]
mod look_gpu_tests;
#[cfg(test)]
mod panorama_gpu_tests;
#[cfg(test)]
mod settings_gpu_tests;
