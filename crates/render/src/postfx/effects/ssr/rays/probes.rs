//! Each static object's reflection-probe blend by its slot, as the forward pass packs it into
//! an instance (`ReflectionProbes::probe_for` at the object's centre): a ray hit reads the probe
//! the surface reads on screen (`ssr_shade.wgsl`'s `rays_probe_blends`). Redone only when the
//! tracing scene, its ray tree's placed objects or what a blend reads of the resident probes
//! (`ReflectionProbe::blend_inputs`) changed: a realtime probe's new cube or a tweened
//! `intensity` redoes nothing.

use wgpu::util::DeviceExt;

use crate::Renderer;
use rusty_scene::lighting::reflection_probe::BlendInputs;
use rusty_scene::SceneId;

pub(super) struct HitProbes {
    pub buffer: wgpu::Buffer,
    key: (SceneId, u64, Vec<BlendInputs>),
    blends: Vec<u32>,
}

fn blends_buffer(device: &wgpu::Device, blends: &[u32]) -> wgpu::Buffer {
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("SSR Rays Probe Blends"),
        contents: bytemuck::cast_slice(if blends.is_empty() { &[0u32] } else { blends }),
        usage: wgpu::BufferUsages::STORAGE,
    })
}

impl Renderer {
    /// After the frame placed its probes; `owner`'s static objects' blends.
    pub(super) fn ray_probe_blends(&mut self, owner: SceneId) -> Option<wgpu::Buffer> {
        let rs = self.retained.scene(owner)?;
        let probes = self
            .reflection_probes
            .active()
            .iter()
            .map(|p| p.blend_inputs())
            .collect();
        let key = (owner, rs.rays.generation(), probes);
        let held = self.ssr_rays.probes.as_ref();
        if let Some(held) = held.filter(|h| h.key == key) {
            return Some(held.buffer.clone());
        }
        let statics = rs.objects().map(|(_, o)| o).filter(|o| o.is_static);
        let mut blends = Vec::new();
        for o in statics {
            let slot = o.slot as usize;
            if blends.len() <= slot {
                blends.resize(slot + 1, 0);
            }
            blends[slot] = self.reflection_probes.probe_for(o.centre(o.bounds));
        }
        #[cfg(test)]
        {
            self.ssr_rays.probe_builds += 1;
        }
        let kept = self.ssr_rays.probes.take().filter(|h| h.blends == blends);
        let buffer = kept.map_or_else(|| blends_buffer(&self.device, &blends), |h| h.buffer);
        self.ssr_rays.probes = Some(HitProbes {
            buffer: buffer.clone(),
            key,
            blends,
        });
        Some(buffer)
    }
}
