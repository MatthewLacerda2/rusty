//! The `Dissolve` shape: the pixels cut since the last frame are drawn once more, and each writes
//! a particle into its emitter's ring (`forward/dust.wgsl`). The CPU never counts them.

mod hold;
mod pipeline;
mod run;
#[cfg(test)]
mod tests;
mod uniform;

#[cfg(test)]
pub(crate) use pipeline::dust_entries;
pub(crate) use pipeline::{dust_layout, dust_pipelines};

use rusty_core::collections::Map;
use rusty_scene::{Scene, SceneId};

use super::GpuParticles;
use crate::Renderer;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Cut {
    slot: u32,
    amount: f32,
    transparent: bool,
}

/// The mask values from `from` up to the amount were cut this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Band {
    slot: u32,
    from: f32,
    transparent: bool,
}

pub(crate) struct Dust {
    next: wgpu::Buffer,
    uniform: Option<wgpu::Buffer>,
    last: Map<u32, f32>,
    owed: Vec<Band>,
    /// The sim's running seconds by which every particle born so far is dead.
    until: Option<f64>,
    spawns: u32,
}

impl Dust {
    pub(super) fn new(device: &wgpu::Device) -> Self {
        Self {
            next: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Dissolve Ring Head"),
                size: 4,
                usage: wgpu::BufferUsages::STORAGE,
                mapped_at_creation: false,
            }),
            uniform: None,
            last: Map::default(),
            owed: Vec::new(),
            until: None,
            spawns: 0,
        }
    }

    pub(super) fn alive(&self) -> bool {
        self.until.is_some()
    }

    /// Then the ring is to be cleared: a gap longer than their lives left them unstepped.
    pub(super) fn expired(&mut self, time: f64) -> bool {
        self.until.take_if(|until| time > *until).is_some()
    }

    pub(super) fn reset(&mut self) {
        self.until = None;
        self.forget();
    }

    /// What is cut before the next frame then spawns nothing.
    pub(super) fn forget(&mut self) {
        self.last = Map::default();
        self.owed.clear();
    }

    fn follow(&mut self, cuts: &[Cut], spawns: bool) {
        let band = |c: &Cut| {
            let from = *self.last.get(&c.slot)?;
            let (slot, transparent) = (c.slot, c.transparent);
            (spawns && c.amount > from).then_some(Band {
                slot,
                from,
                transparent,
            })
        };
        self.owed = cuts.iter().filter_map(band).collect();
        self.last = cuts.iter().map(|c| (c.slot, c.amount)).collect();
    }
}

impl GpuParticles {
    pub(crate) fn dusts(&self, key: (SceneId, u32)) -> bool {
        let dust = self.emitters.get(&key).and_then(|e| e.dust.as_ref());
        dust.is_some_and(|d| !d.owed.is_empty())
    }

    pub(crate) fn dusting(&self, scene: SceneId) -> Vec<u32> {
        let own = self.emitters.keys().filter(|key| key.0 == scene);
        own.filter(|key| self.dusts(**key))
            .map(|key| key.1)
            .collect()
    }
}

impl Renderer {
    /// After `extract`, and never for a capture, which would spend the bands.
    pub(crate) fn follow_dissolves(&mut self, scene: &Scene) {
        let objects = self.retained.scene(scene.id());
        let (shaders, materials) = (&self.surface_shaders, &self.materials);
        for (&(owner, id), buffers) in &mut self.particle_renderer.gpu.emitters {
            let Some(dust) = buffers.dust.as_mut().filter(|_| owner == scene.id()) else {
                continue;
            };
            let Some(emitter) = scene.world.particles(id) else {
                continue;
            };
            if !scene.world.is_active_in_hierarchy(id) {
                continue;
            }
            let slots = objects.and_then(|s| s.object(id)).map(|o| &o.slots);
            let cuts: Vec<Cut> = (0..)
                .zip(slots.into_iter().flatten())
                .filter_map(|(slot, s)| {
                    let layout = shaders.params(s.key.pipeline)?;
                    let amount = layout.dissolved(materials.values_of(s.key.material)?)?;
                    Some(Cut {
                        slot,
                        amount,
                        transparent: s.transparent,
                    })
                })
                .collect();
            dust.follow(&cuts, emitter.active && emitter.particle_cap() > 0);
        }
    }
}
