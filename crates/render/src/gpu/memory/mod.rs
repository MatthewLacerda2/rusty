//! What the card has, and what each part of the renderer holds of it: `Debug.Stats`'
//! `video_memory`. Each part keeps its own count as it allocates and frees; this only adds up.

pub(crate) mod card;
mod watch;

use std::time::Instant;

use crate::Renderer;
use rusty_core::frame_stats::{MemoryPart, VideoMemory};
use rusty_gpu::targets;
pub use rusty_gpu::targets::TargetTexture;
pub(crate) use rusty_gpu::targets::TargetView;
use rusty_scene::Scene;
pub(crate) use watch::MemoryWatch;
#[cfg(test)]
pub(crate) use watch::Reader;

impl Renderer {
    /// Whether the lamps' atlas follows the card's room, as a window's does. A headless renderer's
    /// is as on a card that cannot say.
    pub fn fit_memory(&mut self, allowed: bool) {
        self.memory.fits = allowed;
    }

    /// The card is as `reader` says, now and from here on.
    #[cfg(test)]
    pub(crate) fn pretend_card(&mut self, reader: Reader) {
        self.memory.reader = reader;
        self.read_card(Instant::now());
    }

    fn read_card(&mut self, now: Instant) {
        self.memory.read_at = Some(now);
        self.memory.card = (self.memory.reader)(&self.device);
        self.memory.atlas = self.shadow_renderer.map_bytes()[1];
    }

    /// Whether the next frames work out what each part wants. The first one asked reads the
    /// card again.
    pub fn ask_video_memory(&mut self, asked: bool) {
        let watch = &mut self.memory;
        if asked && !watch.asked {
            watch.read_at = None;
        }
        watch.asked = asked;
    }

    /// The last main frame's.
    pub fn video_memory(&self) -> Option<VideoMemory> {
        self.memory.table
    }

    /// Call once the frame's counters are in.
    pub(crate) fn note_video_memory(&mut self, scene: &Scene, texture_budget_mb: u32) {
        if self.is_aside() {
            return;
        }
        let now = Instant::now();
        let hardware = self.frame_counters.ray_tree_hardware > 0;
        if !hardware {
            self.memory.structures = 0;
        }
        if self.memory.due(now) {
            self.read_card(now);
            if self.memory.asked && hardware {
                self.memory.structures = crate::stats::ray_structures(&self.device);
            }
        }
        let parts = self.memory_parts(scene, texture_budget_mb);
        let card = self.memory.card;
        self.memory.table = Some(VideoMemory { card, parts });
    }

    fn memory_parts(
        &mut self,
        scene: &Scene,
        texture_budget_mb: u32,
    ) -> [MemoryPart; rusty_core::frame_stats::MEMORY_PARTS] {
        let asked = self.memory.asked;
        let c = self.frame_counters;
        let [sun, lamps] = self.shadow_renderer.map_bytes();
        let reflections = self.reflection_probes.gpu_bytes();
        let budget = u64::from(texture_budget_mb) << 20;
        let meshes =
            c.mesh_bytes + self.hiz.clusters.pool.bytes() + self.draw_buffers.skins_spare();
        let part = |name, held| MemoryPart {
            name,
            held,
            limit: None,
            wanted: asked.then_some(held),
        };
        [
            MemoryPart {
                limit: self.streams_textures().then_some(budget),
                wanted: asked.then(|| self.wanted_textures(c.texture_bytes)),
                ..part("textures", c.texture_bytes)
            },
            MemoryPart {
                limit: Some(scene.lighting_settings.reflections.budget_bytes()),
                wanted: asked.then(|| self.wanted_reflections(scene, reflections)),
                ..part("reflections", reflections)
            },
            MemoryPart {
                limit: Some(self.lamp_atlas_limit()),
                wanted: asked.then(|| self.shadow_renderer.atlas.wanted.max(lamps)),
                ..part("lamp_atlas", lamps)
            },
            part("sun_maps", sun),
            part("lightmaps", c.lightmap_bytes),
            part("meshes", meshes),
            part("targets", targets::held()),
            part("ray_structures", c.ray_tree_bytes + self.memory.structures),
            part("surface_cache", c.surface_cache_bytes),
        ]
    }
}

#[cfg(test)]
mod gpu_tests;
