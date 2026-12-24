//! What the CPU tells `grass_cull.wgsl` of a camera's cells.

use glam::{Vec2, Vec3};

use crate::draw::batch::DrawBatch;
use crate::gpu::layout_entries::{storage_entry, uniform_entry};
use crate::grass::draw::GrassDraws;
use crate::grass::thin::Thin;

/// Mirrors `grass_cull.wgsl`'s `Params`.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct Params {
    pub view_proj: [f32; 16],
    pub planes: [[f32; 4]; 6],
    pub eye: [f32; 3],
    pub cells: u32,
    pub size: [f32; 2],
    pub levels: u32,
    pub _pad: u32,
}

/// Mirrors `grass_cull.wgsl`'s `Field`: a meadow's.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(in crate::grass) struct FieldRow {
    origin: [f32; 3],
    side: f32,
    thin: Thin,
    low: f32,
    high: f32,
    lean: f32,
    judged: u32,
}

/// What may drop a clump besides its distance.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::grass) enum Judged {
    /// Nothing: a shader may move it anywhere.
    No = 0,
    /// The view alone, by how far it sways: as objects, no pyramid hides what moves.
    ByView = 1,
    ByDepth = 2,
}

impl Judged {
    pub(in crate::grass) fn of(moves: bool, lean: Option<f32>) -> Self {
        match (moves, lean.is_some_and(f32::is_finite)) {
            (false, _) => Self::ByDepth,
            (true, true) => Self::ByView,
            (true, false) => Self::No,
        }
    }
}

impl FieldRow {
    /// `low` and `high` are the clump mesh's.
    pub(in crate::grass) fn new(
        (origin, thin): (Vec3, Thin),
        (low, high): (Vec3, Vec3),
        (judged, lean): (Judged, f32),
    ) -> Self {
        let side = low.abs().max(high.abs());
        Self {
            origin: origin.to_array(),
            side: Vec2::new(side.x, side.z).length(),
            thin,
            low: low.y,
            high: high.y,
            lean: if judged == Judged::No { 0.0 } else { lean },
            judged: judged as u32,
        }
    }
}

/// Mirrors `grass_cull.wgsl`'s `Cell`: a batch's.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct CellRow {
    first: u32,
    count: u32,
    into: u32,
    field: u32,
    index_count: u32,
    first_index: u32,
    near: f32,
    far: f32,
}

pub(super) fn rows(draws: &GrassDraws) -> (Vec<CellRow>, u32) {
    let mut into = 0;
    let row = |(batch, &(field, near, far)): (&DrawBatch, _)| {
        let count = batch.instances.len() as u32;
        into += count;
        CellRow {
            first: batch.instances.start,
            count,
            into: into - count,
            field,
            index_count: batch.key.indices.len(),
            first_index: batch.key.indices.start,
            near,
            far,
        }
    };
    let rows = draws.batches.iter().zip(&draws.spans).map(row).collect();
    (rows, into)
}

pub(super) fn layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let compute = wgpu::ShaderStages::COMPUTE;
    let written = |binding| wgpu::BindGroupLayoutEntry {
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only: false },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        ..storage_entry(binding, compute)
    };
    let pyramid = wgpu::BindGroupLayoutEntry {
        binding: 7,
        visibility: compute,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: false },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    };
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Grass Cull"),
        entries: &[
            uniform_entry(0, compute),
            storage_entry(1, compute),
            storage_entry(2, compute),
            storage_entry(3, compute),
            written(4),
            written(5),
            written(6),
            pyramid,
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_shader_moves_is_judged_only_by_how_far_it_sways() {
        assert_eq!(Judged::of(false, None), Judged::ByDepth);
        assert_eq!(Judged::of(true, Some(0.1)), Judged::ByView);
        assert_eq!(Judged::of(true, None), Judged::No);
        assert_eq!(Judged::of(true, Some(f32::NAN)), Judged::No);
    }

    #[test]
    fn a_field_reaches_as_far_as_its_mesh_however_it_is_turned() {
        let corners = (Vec3::new(-3.0, -0.5, -1.0), Vec3::new(1.0, 2.0, 4.0));
        let at = (Vec3::ZERO, Thin::default());
        let row = FieldRow::new(at, corners, (Judged::ByView, 0.2));
        assert_eq!((row.side, row.low, row.high), (5.0, -0.5, 2.0));
        assert_eq!(row.lean, 0.2);
        let free = FieldRow::new(at, corners, (Judged::No, f32::NAN));
        assert_eq!(free.lean, 0.0, "no NaN reaches the shader");
    }
}
