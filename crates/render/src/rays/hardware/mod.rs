//! The scene as the GPU's acceleration structures (`rt/query.wgsl`): one a mesh, and one a
//! top, so a mover never rebuilds the statics'. Once one cannot be made, rays walk in the
//! shader.

mod compact;
mod pipeline;

use std::cell::{Cell, OnceCell};

pub(super) use compact::Blases;
use compact::{Held, Stage, Structure};
pub(crate) use pipeline::{load, RayCompute, RayPipeline};

use super::mesh::Tri;
use super::top::{Place, Roots};
use crate::gpu::ops::CountedQueue as _;
use crate::scene::MeshHandle;
use rusty_components::mesh::MeshRevision;

pub(crate) const FEATURE: wgpu::Features = wgpu::Features::EXPERIMENTAL_RAY_QUERY;
/// The structures `rt::trace`'s group binds.
pub(crate) const BOUND: u32 = 2;
/// `rt/query.wgsl`'s `RT_CASTS` and `RT_SEEN`: what a shadow ray asks for, and others.
const CASTS: u8 = 1;
const SEEN: u8 = 2;
const CORNER: u64 = std::mem::size_of::<Tri>() as u64 / 3;

/// What answers `rt::trace`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Path {
    #[default]
    Shader,
    Hardware,
}

impl Path {
    pub(crate) fn best(device: &wgpu::Device) -> Self {
        match device.features().contains(FEATURE) {
            true => Self::Hardware,
            false => Self::Shader,
        }
    }

    pub(crate) fn defines(self) -> &'static [&'static str] {
        match self {
            Self::Shader => &[],
            Self::Hardware => &[rusty_shadergen::compose::HARDWARE_RAYS],
        }
    }
}

/// The renderer's.
#[derive(Default)]
pub(crate) struct Support {
    layouts: [OnceCell<wgpu::BindGroupLayout>; 2],
    failed: Cell<bool>,
}

impl Support {
    pub(crate) fn layout(&self, device: &wgpu::Device, path: Path) -> &wgpu::BindGroupLayout {
        self.layouts[path as usize].get_or_init(|| super::layout(device, path))
    }

    pub(crate) fn path(&self, device: &wgpu::Device, wanted: bool) -> Path {
        match wanted && !self.failed.get() {
            true => Path::best(device),
            false => Path::Shader,
        }
    }

    /// A failure is said once.
    pub(super) fn held<T>(&self, made: Result<T, String>) -> Option<T> {
        let why = match made {
            Ok(made) => return Some(made),
            Err(why) => why,
        };
        if !self.failed.replace(true) {
            log::warn!(
                "[Render] the GPU's ray tracing structures could not be made ({why}); rays are \
                 traced in the shader instead, with the same image"
            );
        }
        None
    }
}

#[derive(Clone, Copy)]
pub(super) struct Geometry<'a> {
    pub tris: &'a wgpu::Buffer,
    pub roots: &'a Roots,
    /// Not built yet.
    pub joined: &'a [(MeshHandle, MeshRevision)],
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Top {
    Statics,
    Movers,
}

pub(super) struct Structures {
    pub(super) blases: Blases,
    pub(super) tops: [wgpu::Tlas; BOUND as usize],
}

#[cfg(test)]
thread_local! {
    pub(super) static FAIL: Cell<bool> = const { Cell::new(false) };
}

/// Or the first error the device raised.
fn checked<T>(device: &wgpu::Device, make: impl FnOnce() -> T) -> Result<T, String> {
    #[cfg(test)]
    if FAIL.get() {
        return Err("a test".into());
    }
    let memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
    let internal = device.push_error_scope(wgpu::ErrorFilter::Internal);
    let invalid = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let made = make();
    let invalid = pollster::block_on(invalid.pop());
    let internal = pollster::block_on(internal.pop());
    let memory = pollster::block_on(memory.pop());
    match invalid.or(internal).or(memory) {
        Some(error) => Err(error.to_string()),
        None => Ok(made),
    }
}

fn tlas(device: &wgpu::Device, top: Top, instances: usize) -> wgpu::Tlas {
    use wgpu::AccelerationStructureFlags as F;
    let (label, flags) = match top {
        Top::Statics => ("Ray Statics", F::PREFER_FAST_TRACE),
        Top::Movers => ("Ray Movers", F::PREFER_FAST_BUILD),
    };
    device.create_tlas(&wgpu::CreateTlasDescriptor {
        label: Some(label),
        max_instances: (instances + instances / 2 + 16) as u32,
        flags,
        update_mode: wgpu::AccelerationStructureUpdateMode::Build,
    })
}

fn size(tris: u32) -> wgpu::BlasTriangleGeometrySizeDescriptor {
    wgpu::BlasTriangleGeometrySizeDescriptor {
        vertex_format: wgpu::VertexFormat::Float32x3,
        vertex_count: tris * 3,
        index_format: None,
        index_count: None,
        flags: wgpu::AccelerationStructureGeometryFlags::OPAQUE,
    }
}

impl Structures {
    /// `kept` meshes are not built again.
    pub(super) fn whole(
        gpu: (&wgpu::Device, &wgpu::Queue),
        geometry: Geometry,
        kept: Blases,
        [statics, movers]: [&[Place]; 2],
    ) -> Result<Self, String> {
        let device = gpu.0;
        let mut made = checked(device, || Self {
            blases: kept,
            tops: [
                tlas(device, Top::Statics, statics.len()),
                tlas(device, Top::Movers, movers.len()),
            ],
        })?;
        made.build(
            gpu,
            geometry,
            &[(Top::Statics, statics), (Top::Movers, movers)],
        )?;
        Ok(made)
    }

    /// Whether a top was made anew, for want of room.
    pub(super) fn build(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        geometry: Geometry,
        tops: &[(Top, &[Place])],
    ) -> Result<bool, String> {
        checked(device, || {
            let sizes = self.join((device, queue), geometry);
            let mut grown = false;
            for &(top, places) in tops {
                grown |= self.place(device, top, (geometry.roots, places))?;
            }
            let entries: Vec<wgpu::BlasBuildEntry> = sizes
                .iter()
                .filter_map(|(mesh, first, size)| {
                    Some(wgpu::BlasBuildEntry {
                        blas: &self.blases.get(mesh)?.blas,
                        geometry: wgpu::BlasGeometries::TriangleGeometries(vec![
                            wgpu::BlasTriangleGeometry {
                                size,
                                vertex_buffer: geometry.tris,
                                first_vertex: first * 3,
                                vertex_stride: CORNER,
                                index_buffer: None,
                                first_index: None,
                                transform_buffer: None,
                                transform_buffer_offset: None,
                            },
                        ]),
                    })
                })
                .collect();
            let mut encoder = device.create_command_encoder(&Default::default());
            let built = tops.iter().map(|&(top, _)| &self.tops[top as usize]);
            encoder.build_acceleration_structures(&entries, built);
            queue.counted_submit(std::iter::once(encoder.finish()));
            Ok(grown)
        })?
    }

    /// What each joined mesh is built from.
    fn join(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        geometry: Geometry,
    ) -> Vec<(MeshHandle, u32, wgpu::BlasTriangleGeometrySizeDescriptor)> {
        use wgpu::AccelerationStructureFlags as F;
        let mut sizes = Vec::new();
        for &(mesh, revision) in geometry.joined {
            let Some(&Some(root)) = geometry.roots.get(&mesh) else {
                continue;
            };
            let size = size(root.tris);
            let descriptor = wgpu::CreateBlasDescriptor {
                label: Some("Ray Mesh"),
                flags: F::PREFER_FAST_TRACE | F::ALLOW_COMPACTION,
                update_mode: wgpu::AccelerationStructureUpdateMode::Build,
            };
            let descriptors = vec![size.clone()];
            let sized = wgpu::BlasGeometrySizeDescriptors::Triangles { descriptors };
            let blas = device.create_blas(&descriptor, sized);
            let held = Held {
                revision,
                tris: root.tris,
                blas: Structure::new(blas, queue),
                stage: Stage::Built,
            };
            self.blases.insert(mesh, held);
            sizes.push((mesh, root.tri, size));
        }
        sizes
    }

    /// In `rt_instances`' order, which an instance's index names.
    fn place(
        &mut self,
        device: &wgpu::Device,
        top: Top,
        (roots, places): (&Roots, &[Place]),
    ) -> Result<bool, String> {
        let instances: Option<Vec<wgpu::TlasInstance>> = places
            .iter()
            .map(|p| {
                let (blas, root) = (&self.blases.get(&p.mesh)?.blas, (*roots.get(&p.mesh)?)?);
                let rows = p.world.transpose().to_cols_array();
                let mut rows_3x4 = [0.0; 12];
                rows_3x4.copy_from_slice(&rows[..12]);
                let mask = (u8::from(p.casts) * CASTS) | (u8::from(p.seen) * SEEN);
                Some(wgpu::TlasInstance::new(blas, rows_3x4, root.tri, mask))
            })
            .collect();
        let instances = instances.ok_or("a placed mesh has no structure")?;
        let held = &mut self.tops[top as usize];
        let grown = held.get().len() < instances.len();
        if grown {
            *held = tlas(device, top, instances.len());
        }
        let room = held.get().len();
        let slots = held.get_mut_slice(0..room).ok_or("a top lost its room")?;
        let placed = instances.into_iter().map(Some);
        for (slot, instance) in slots
            .iter_mut()
            .zip(placed.chain(std::iter::repeat_with(|| None)))
        {
            *slot = instance;
        }
        Ok(grown)
    }
}

#[cfg(test)]
#[path = "gpu_tests.rs"]
mod gpu_tests;
#[cfg(test)]
#[path = "submit_gpu_tests.rs"]
mod submit_gpu_tests;
#[cfg(test)]
#[path = "switch_gpu_tests.rs"]
mod switch_gpu_tests;
