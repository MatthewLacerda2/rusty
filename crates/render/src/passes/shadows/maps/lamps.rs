//! The lamps' atlas, sized for the frame about to be drawn.

use std::time::Instant;

use super::super::atlas::{cell_bytes, Ask, AtlasFit, AtlasSize, Change, Frame, Reach, Want};
use crate::gpu::commands::Commands;
use crate::Renderer;
use rusty_core::settings::quality::ShadowQuality;
use rusty_scene::{Camera, Scene};

impl Renderer {
    /// A size changes here alone, before a frame's lamps are given their tiles. `ids` are the
    /// staged lights'.
    pub(super) fn size_lamp_atlas(
        &mut self,
        commands: &mut Commands,
        scene: &Scene,
        (camera, capture): (&Camera, bool),
        quality: &ShadowQuality,
        ids: &[u32],
    ) {
        if self.capture.static_only {
            // A bake's follows no preset; the next frame drawn puts the player's back.
            self.shadow_renderer.atlas.resize(AtlasSize::UNSAID);
            return;
        }
        let spare = self.memory.spare();
        let players = !capture && !self.is_aside();
        if !players && spare.is_some() {
            return;
        }
        let asks = players && (spare.is_some() || self.memory.asked());
        let want = asks.then(|| self.lamps_want(scene, camera, quality, ids));
        let atlas = &mut self.shadow_renderer.atlas;
        if let Some(want) = want {
            atlas.wanted = cell_bytes(want.now);
        }
        let ask = Ask {
            wish: quality.lamp_atlas_resolution,
            want,
            spare,
            unmade: !atlas.is_made(),
        };
        let now = Instant::now();
        let in_view = atlas.slots.in_view();
        match atlas.fit.decide(now, &ask, in_view) {
            Some(Change::Refit(size)) => {
                let free = self.memory.free().unwrap_or(u64::MAX);
                atlas.refit(commands.encoder(), size, free);
                self.memory.put_off(now);
            }
            Some(Change::Anew(_)) => self.memory.put_off(now),
            None => {}
        }
        if let Some(size) = atlas.fit.held_back() {
            atlas.slots.vacate(size);
        }
        // Another scene's or wish's, or a bake's went before.
        atlas.resize(atlas.fit.size());
    }

    fn lamps_want(
        &self,
        scene: &Scene,
        camera: &Camera,
        quality: &ShadowQuality,
        ids: &[u32],
    ) -> Want {
        let atlas = &self.shadow_renderer.atlas;
        let staged = self.clusters.staged();
        let frame = Frame {
            // Not cut to the lights this camera shades: turning round shades the others.
            lights: if quality.active { &staged } else { &[] },
            ids,
            view_proj: glam::Mat4::IDENTITY,
            eye: camera.position,
            size: atlas.size(),
            reach: Reach::of(quality.lamp_distance),
        };
        Want::of(&frame, atlas.slots.of_scene(scene.id()), &atlas.capture)
    }

    /// The size the next frame's lamps get, but for what the player's own frame decides.
    pub(crate) fn lamp_atlas_size(&self) -> AtlasSize {
        let wish = self.quality.shadows.lamp_atlas_resolution;
        AtlasFit::fixed(wish, self.memory.spare())
            .unwrap_or_else(|| self.shadow_renderer.atlas.fit.size())
    }

    /// Bytes the atlas may take; 0 with shadows off.
    pub(crate) fn lamp_atlas_limit(&self) -> u64 {
        use rusty_core::settings::quality::LampAtlas;
        let quality = self.shadow_quality();
        let spare = self.memory.spare();
        let size = match (quality.lamp_atlas_resolution, spare) {
            (_, None) => self.lamp_atlas_size(),
            (LampAtlas::Auto, Some(spare)) => AtlasSize::within(spare),
            (LampAtlas::Side(side), Some(spare)) => {
                AtlasSize::of_side(side).min(AtlasSize::within(spare))
            }
        };
        if quality.active {
            size.bytes()
        } else {
            0
        }
    }
}

#[cfg(test)]
mod fresh_gpu_tests;
#[cfg(test)]
mod gpu_tests;
#[cfg(test)]
mod short_gpu_tests;
