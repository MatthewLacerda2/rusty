//! The probe cube array is the only copy of a resident cube, so the byte budget bounds all probe
//! memory.

mod admit;
mod carry;
mod frame;
mod gpu;
mod pack;
pub(crate) mod slots;
pub(crate) mod uniform;

use std::collections::HashMap;

use glam::Vec3;

use self::admit::admitted;
pub(crate) use self::pack::pack_blend;
use self::slots::SlotTable;
pub(crate) use self::slots::{MAX_REFLECTION_PROBES, SPARE_SLOTS};
pub(crate) use self::uniform::ReflectionProbeUniform;
use super::cubemap::{CubeShape, CubemapTexture};
use rusty_scene::{PreparedProbes, ReflectionProbe};

/// In texels: the largest face a probe bakes at.
pub(crate) const MAX_FACE: u32 = *ReflectionProbe::RESOLUTION.end();

/// A probe, its cube's shape, and how many mips below the array's base the chain starts.
type Resident<'a> = (&'a ReflectionProbe, CubeShape, u32);

type Placing<'a, 'p> = (
    &'a [(&'p ReflectionProbe, CubeShape)],
    &'a [(String, CubeShape)],
);

pub(super) type Shown<'a> = (
    &'a dyn Fn(&str) -> bool,
    &'a dyn Fn(&str) -> Option<(String, f32)>,
);

/// A cube to copy in: path, shape, slot, mips down it lands.
pub(super) type CubeCopy = (String, CubeShape, usize, u32);

pub(crate) struct ProbeArray {
    texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    face: u32,
    mips: u32,
    cubes: usize,
    format: wgpu::TextureFormat,
    table: SlotTable,
    shapes: HashMap<String, Option<CubeShape>>,
    active: PreparedProbes,
    uniforms: [ReflectionProbeUniform; MAX_REFLECTION_PROBES],
    #[cfg(test)]
    pub(crate) copies: usize,
    #[cfg(test)]
    pub(crate) loads: usize,
}

impl ProbeArray {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let (texture, view) = gpu::stand_in(device);
        let format = gpu::cube_format(device.features(), device.adapter_info().device_type);
        Self {
            texture,
            view,
            face: 1,
            mips: 1,
            cubes: 1,
            format,
            table: SlotTable::default(),
            shapes: HashMap::new(),
            active: PreparedProbes::default(),
            uniforms: [ReflectionProbeUniform::default(); MAX_REFLECTION_PROBES],
            #[cfg(test)]
            copies: 0,
            #[cfg(test)]
            loads: 0,
        }
    }

    pub(crate) fn probe_for(&self, centre: Vec3) -> u32 {
        pack_blend(self.active.blend(centre))
    }

    pub(crate) fn active(&self) -> &[ReflectionProbe] {
        self.active.probes()
    }

    pub(crate) fn resident(&self, probe: &ReflectionProbe) -> Option<usize> {
        self.active.probes().iter().position(|r| r == probe)
    }

    pub(crate) fn uniforms(&self) -> &[ReflectionProbeUniform; MAX_REFLECTION_PROBES] {
        &self.uniforms
    }

    pub(crate) fn format(&self) -> wgpu::TextureFormat {
        self.format
    }

    /// As a real GPU would, where the device has BC. Call before any cube is resident.
    #[cfg(test)]
    pub(crate) fn force_bc6h(&mut self, device: &wgpu::Device) {
        self.format = gpu::cube_format(device.features(), wgpu::DeviceType::DiscreteGpu);
    }

    /// Call before any cube is resident.
    #[cfg(test)]
    pub(crate) fn force_uncompressed(&mut self) {
        self.format = wgpu::TextureFormat::Rgba16Float;
    }

    #[cfg(test)]
    pub(crate) fn face(&self) -> u32 {
        self.face
    }

    pub(crate) fn forget(&mut self, stale: impl Fn(&str) -> bool) {
        self.table.forget(&stale);
        self.shapes.retain(|p, _| !stale(p));
    }

    fn place(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        (wanted, reserve): Placing,
        (shows, fades): Shown,
        budget: u64,
    ) -> (Vec<CubeCopy>, bool) {
        let kept = admitted(wanted);
        if kept.is_empty() {
            self.activate(&[], &[]);
            return (Vec::new(), self.release_if_empty(device));
        }
        let shapes: Vec<CubeShape> = (kept.iter().map(|k| k.1))
            .chain(reserve.iter().map(|r| r.1))
            .collect();
        let (face, mips) = self.target_size(&shapes);
        let kept: Vec<Resident> = kept
            .into_iter()
            .map(|(p, c)| (p, c, (face / c.size).trailing_zeros()))
            .collect();
        let mut unique = distinct_cubes(&kept);
        unique.extend(reserve.iter().map(|(k, c)| (k.as_str(), *c)));
        let held = carry::held(&self.table, &unique);
        if face != self.face || mips != self.mips {
            self.table.clear();
        }
        let paths: Vec<&str> = unique.iter().map(|(p, _)| *p).collect();
        let room = budget / frame::array_bytes(face, 1, self.format).max(1);
        let plan = self.table.plan(&paths, room as usize);
        let slot_of = |path: &str| plan.slot_of[paths.iter().position(|p| *p == path).unwrap()];
        // Moving a resident cube changes one of these.
        let rebuilt = plan.capacity != self.cubes || (face, mips) != (self.face, self.mips);
        if rebuilt {
            self.cubes = plan.capacity;
            let old = self.texture.clone();
            (self.texture, self.view) =
                gpu::array_texture(device, face, mips, self.cubes, self.format);
            (self.face, self.mips) = (face, mips);
            carry::carry((device, queue), (&old, &self.texture), &held, slot_of);
        }
        let copies = (plan.copies.iter())
            .filter_map(|&slot| {
                let k = plan.slot_of.iter().position(|&s| s == slot).unwrap();
                let (path, shape) = unique[k];
                let shift = (face / shape.size).trailing_zeros();
                let carried = held.iter().any(|h| h.path == path);
                (!carried).then(|| (path.to_string(), shape, slot, shift))
            })
            .collect();
        let (shown, layers): (Vec<Resident>, Vec<u32>) = (kept.iter())
            .filter(|r| shows(&r.0.cubemap_path))
            .map(|r| (*r, slot_of(&r.0.cubemap_path) as u32))
            .unzip();
        self.activate(&shown, &layers);
        self.fade(&shown, fades);
        (copies, rebuilt)
    }

    pub(in crate::ibl) fn slot(&self, path: &str, size: u32) -> Option<(u32, u32)> {
        let slot = self.table.slot_of(path)?;
        let fits = size > 0 && self.face.is_multiple_of(size);
        fits.then(|| (slot as u32, (self.face / size).trailing_zeros()))
    }

    pub(in crate::ibl) fn texture(&self) -> &wgpu::Texture {
        &self.texture
    }

    pub(in crate::ibl) fn know(&mut self, path: &str, shape: CubeShape) {
        self.shapes.insert(path.to_string(), Some(shape));
    }

    fn fill(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        cubes: &[(CubemapTexture, usize, u32)],
    ) {
        gpu::copy_into(device, queue, &self.texture, cubes);
        #[cfg(test)]
        {
            self.copies += cubes.len();
        }
    }

    fn target_size(&self, cubes: &[CubeShape]) -> (u32, u32) {
        let face = cubes.iter().map(|cube| cube.size).max().unwrap_or(1);
        let mips = cubes
            .iter()
            .map(|cube| (face / cube.size).trailing_zeros() + cube.mips)
            .max()
            .unwrap_or(1);
        if self.face == face && mips <= self.mips {
            return (face, self.mips);
        }
        (face, mips)
    }

    fn fade(&mut self, shown: &[Resident], fades: &dyn Fn(&str) -> Option<(String, f32)>) {
        for (uniform, (probe, ..)) in self.uniforms.iter_mut().zip(shown) {
            let Some((old, weight)) = fades(&probe.cubemap_path) else {
                continue;
            };
            if let Some(slot) = self.table.slot_of(&old) {
                uniform.fade = [slot as f32, weight, 0.0, 0.0];
            }
        }
    }

    fn activate(&mut self, kept: &[Resident], layers: &[u32]) {
        self.active.update(kept.iter().map(|r| r.0));
        for (i, (&(probe, cube, shift), &layer)) in kept.iter().zip(layers).enumerate() {
            self.uniforms[i] = ReflectionProbeUniform::of(probe, shift, cube.mips, layer);
        }
        // No draw names these slots, but the shader reads slot 0's fallback flag on every draw.
        self.uniforms[kept.len()..].fill(ReflectionProbeUniform::default());
    }
}

fn distinct_cubes<'a>(kept: &[Resident<'a>]) -> Vec<(&'a str, CubeShape)> {
    let mut unique: Vec<(&str, CubeShape)> = Vec::new();
    for &(probe, shape, _) in kept {
        if !unique.iter().any(|u| u.0 == probe.cubemap_path) {
            unique.push((probe.cubemap_path.as_str(), shape));
        }
    }
    unique
}

#[cfg(test)]
#[path = "gpu_tests.rs"]
pub(crate) mod gpu_tests;
