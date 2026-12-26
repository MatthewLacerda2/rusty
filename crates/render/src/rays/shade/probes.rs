//! Each traced object's reflection-probe blend by its slot, as the forward pass packs it into
//! an instance (`ReflectionProbes::probe_for` at the object's centre): a ray hit reads the probe
//! the surface reads on screen (`rt/shade.wgsl`'s `rays_probe_blends`). The statics' are
//! redone only when the tracing scene, its static top or what a blend reads of the resident
//! probes (`ReflectionProbe::blend_inputs`) changed; the moving objects' over them when those
//! move.

use crate::gpu::ops::{remade, KeptList};
use wgpu::util::DeviceExt;

use crate::gpu::ops::CountedQueue as _;
use crate::Renderer;
use rusty_scene::lighting::reflection_probe::BlendInputs;
use rusty_scene::SceneId;

type StaticKey = (SceneId, u64, Vec<BlendInputs>);

pub(super) struct HitProbes {
    pub buffer: wgpu::Buffer,
    key: StaticKey,
    statics: Vec<u32>,
    moving: u64,
    blends: Vec<u32>,
}

fn blends_buffer(device: &wgpu::Device, blends: &[u32]) -> wgpu::Buffer {
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Ray Shade Probe Blends"),
        contents: bytemuck::cast_slice(if blends.is_empty() { &[0u32] } else { blends }),
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
    })
}

fn put(blends: &mut Vec<u32>, slot: u32, blend: u32) {
    let slot = slot as usize;
    if blends.len() <= slot {
        blends.resize(slot + 1, 0);
    }
    blends[slot] = blend;
}

impl Renderer {
    /// After the frame placed its probes.
    pub(super) fn ray_probe_blends(&mut self, owner: SceneId) -> Option<wgpu::Buffer> {
        let rs = self.retained.scene(owner)?;
        let probes = self
            .reflection_probes
            .active()
            .iter()
            .map(|p| p.blend_inputs())
            .collect();
        let key = (owner, rs.rays.generation(), probes);
        let moving = rs.rays.moving_generation();
        let held = self.ray_shade.probes.take();
        let held = held.filter(|h| h.key.0 == owner);
        if let Some(h) = held.as_ref().filter(|h| h.key == key && h.moving == moving) {
            let buffer = h.buffer.clone();
            self.ray_shade.probes = held;
            return Some(buffer);
        }
        let statics = match held.as_ref().filter(|h| h.key == key) {
            Some(h) => h.statics.clone(),
            None => self.static_blends(owner)?,
        };
        let rs = self.retained.scene(owner)?;
        remade(KeptList::RayProbes);
        let mut blends = statics.clone();
        for &(slot, centre) in rs.rays.moving_centres() {
            put(&mut blends, slot, self.reflection_probes.probe_for(centre));
        }
        #[cfg(test)]
        {
            self.ray_shade.moving_probe_builds += 1;
        }
        let buffer = match held {
            Some(h) if h.blends == blends => h.buffer,
            Some(h) if h.buffer.size() >= (blends.len() * 4) as u64 && !blends.is_empty() => {
                let bytes = bytemuck::cast_slice(&blends);
                self.queue.counted_write_buffer(&h.buffer, 0, bytes);
                h.buffer
            }
            _ => blends_buffer(&self.device, &blends),
        };
        self.ray_shade.probes = Some(HitProbes {
            buffer: buffer.clone(),
            key,
            statics,
            moving,
            blends,
        });
        Some(buffer)
    }

    fn static_blends(&mut self, owner: SceneId) -> Option<Vec<u32>> {
        let rs = self.retained.scene(owner)?;
        remade(KeptList::RayProbes);
        let statics = rs.objects().map(|(_, o)| o).filter(|o| o.is_static);
        let mut blends = Vec::new();
        for o in statics {
            put(
                &mut blends,
                o.slot,
                self.reflection_probes.probe_for(o.centre(o.bounds)),
            );
        }
        #[cfg(test)]
        {
            self.ray_shade.probe_builds += 1;
        }
        Some(blends)
    }
}
