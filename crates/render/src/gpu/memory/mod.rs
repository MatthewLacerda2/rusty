//! What the card has, and what each part of the renderer holds of it: `Debug.Stats`'
//! `video_memory`. Each part keeps its own count as it allocates and frees; this only adds up.

pub(crate) mod card;
mod targets;

use std::time::{Duration, Instant};

use crate::Renderer;
use rusty_core::frame_stats::{CardMemory, MemoryPart, VideoMemory};
use rusty_scene::Scene;
pub use targets::TargetTexture;
pub(crate) use targets::TargetView;

/// Between two readings of the card.
const EVERY: Duration = Duration::from_secs(1);

pub(crate) struct MemoryWatch {
    /// Whether someone reads the stats: only then is what a part wants worked out.
    asked: bool,
    read_at: Option<Instant>,
    card: Option<CardMemory>,
    /// The hardware's ray structures, whose sizes only the allocator knows; read with the card
    /// while asked.
    structures: u64,
    table: Option<VideoMemory>,
}

impl MemoryWatch {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        Self {
            asked: false,
            read_at: Some(Instant::now()),
            card: card::of_device(device),
            structures: 0,
            table: None,
        }
    }

    fn due(&self, now: Instant) -> bool {
        (self.read_at).is_none_or(|at| now.saturating_duration_since(at) >= EVERY)
    }

    pub(crate) fn asked(&self) -> bool {
        self.asked
    }
}

impl Renderer {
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
            self.memory.read_at = Some(now);
            self.memory.card = card::of_device(&self.device);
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
        let shadows = self.shadow_quality();
        let [sun, lamps] = self.shadow_renderer.map_bytes();
        let reflections = self.reflection_probes.gpu_bytes();
        let budget = u64::from(texture_budget_mb) << 20;
        let meshes = c.mesh_bytes + self.hiz.clusters.pool.bytes();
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
                limit: Some(match shadows.active {
                    true => crate::shadows::atlas::bytes(shadows.lamp_atlas_resolution),
                    false => 0,
                }),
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
#[cfg(test)]
mod tests;
