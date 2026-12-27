//! `GrassRenderer`'s clumps: grown a cell at a time as a camera nears, kept on the GPU, a draw a
//! cell.

mod cast;
pub(crate) mod cull;
mod draw;
mod maps;
mod mask;
mod paint;
mod scatter;
mod surface;
pub(crate) mod thin;

use std::collections::BTreeMap;
use std::ops::Range;

use glam::{Mat3, Vec2, Vec3};

use crate::gpu::draw_buffers::{DRAW_GROUP_BUFFERS, DRAW_GROUP_INSTANCES};
use crate::gpu::grow_buffer::ranges::Ranges;
use crate::gpu::grow_buffer::GrowBuffer;
use crate::gpu::kept::Kept;
use crate::scene::MeshHandle;
pub(crate) use cast::GrassCaster;
pub(crate) use draw::GrassDraws;
use mask::{Mask, Masks};
use paint::{Colours, Paint};
use rusty_components::{MeshComponent, MeshRevision};
use rusty_scene::SceneId;
use scatter::{sow, Clump, Sowing};
use surface::{cell_of, CellAt, Surface, CELL};

const CLUMP_BYTES: u64 = std::mem::size_of::<Clump>() as u64;
/// Every camera's at once: 64 MB.
const MOST_CLUMPS: u32 = 1 << 21;
/// Frames a cell no camera is near stays.
const LINGER: u64 = 60;

pub(crate) struct Grass {
    clumps: GrowBuffer,
    ranges: Ranges,
    limit: u32,
    fields: BTreeMap<(SceneId, u32), Field>,
    masks: Masks,
    colours: Colours,
    frame: u64,
    group: Kept<[wgpu::Buffer; DRAW_GROUP_BUFFERS], wgpu::BindGroup>,
    #[cfg(test)]
    pub(crate) grown: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Ground {
    mesh: MeshHandle,
    revision: MeshRevision,
    turned: Mat3,
    max_slope: f32,
}

type Sown = (Sowing, Mask, Paint);

struct Field {
    ground: Ground,
    surface: Surface,
    sown: Sown,
    cells: BTreeMap<CellAt, Cell>,
    used: u64,
}

struct Cell {
    clumps: Range<u32>,
    /// Its clumps' feet, from the entity's position.
    bounds: (Vec3, Vec3),
    used: u64,
}

impl Grass {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let usage = wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC;
        Self {
            clumps: GrowBuffer::new(device, "Grass Clumps", usage),
            ranges: Ranges::default(),
            limit: MOST_CLUMPS,
            fields: BTreeMap::new(),
            masks: Masks::default(),
            colours: Colours::default(),
            frame: 0,
            group: Kept::default(),
            #[cfg(test)]
            grown: 0,
        }
    }

    pub(crate) fn buffer(&self) -> &wgpu::Buffer {
        self.clumps.buffer()
    }

    pub(crate) fn sweep(&mut self) {
        self.frame += 1;
        let (now, ranges) = (self.frame, &mut self.ranges);
        let left = |used: u64| now - used > LINGER;
        for field in self.fields.values_mut() {
            field.cells.retain(|_, cell| {
                let keep = !left(cell.used);
                if !keep {
                    ranges.free(cell.clumps.clone());
                }
                keep
            });
        }
        self.fields.retain(|_, field| !left(field.used));
    }

    pub(crate) fn forget_masks(&mut self, stale: impl Fn(&str) -> bool) {
        self.masks.forget(&stale);
        self.colours.forget(stale);
    }

    pub(crate) fn retry_masks(&mut self) {
        self.masks.retry();
        self.colours.retry();
    }

    fn field(&mut self, id: (SceneId, u32), mesh: &MeshComponent, (ground, sown): (Ground, Sown)) {
        let read = || {
            let geometry = (mesh.vertices.clone(), mesh.indices.clone());
            Surface::new(geometry, ground.turned, ground.max_slope)
        };
        let field = self.fields.entry(id).or_insert_with(|| Field {
            ground,
            surface: read(),
            sown: sown.clone(),
            cells: BTreeMap::new(),
            used: 0,
        });
        field.used = self.frame;
        if field.ground == ground && field.sown == sown {
            return;
        }
        for cell in std::mem::take(&mut field.cells).into_values() {
            self.ranges.free(cell.clumps);
        }
        if field.ground != ground {
            (field.ground, field.surface) = (ground, read());
        }
        field.sown = sown;
    }

    /// The cells within `reach` metres of `eye` (from the entity's position), nearest first, the
    /// missing ones grown.
    fn grow(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        id: (SceneId, u32),
        (eye, reach): (Vec3, f32),
    ) -> Vec<CellAt> {
        let field = self.fields.get_mut(&id).expect("held by `field`");
        let near = near(&field.surface, eye, reach);
        for &at in &near {
            if let Some(cell) = field.cells.get_mut(&at) {
                cell.used = self.frame;
                continue;
            }
            let (sowing, mask, paint) = &field.sown;
            let clumps = sow((&field.surface, at), sowing, (mask, paint));
            let Some(range) = self.ranges.take(clumps.len() as u32, self.limit) else {
                warn_full();
                break;
            };
            #[cfg(test)]
            {
                self.grown += 1;
            }
            let end = CLUMP_BYTES * u64::from(range.end);
            self.clumps.reserve_kept(device, queue, end);
            let start = CLUMP_BYTES * u64::from(range.start);
            let bytes = bytemuck::cast_slice(&clumps);
            self.clumps.write_at(queue, start, bytes);
            let feet = clumps.iter().map(|c| Vec3::from_array(c.at));
            let open = (Vec3::MAX, Vec3::MIN);
            let cell = Cell {
                clumps: range,
                bounds: feet.fold(open, |(l, h), at| (l.min(at), h.max(at))),
                used: self.frame,
            };
            field.cells.insert(at, cell);
        }
        near
    }
}

impl crate::Renderer {
    /// Once the camera's buffers are uploaded.
    pub(crate) fn grass_group(&mut self) -> wgpu::BindGroup {
        let buffers = &self.draw_buffers;
        let key = buffers.draw_group_buffers(self.grass.buffer());
        let key = key.map(Clone::clone);
        let clumps = key[DRAW_GROUP_INSTANCES].clone();
        let (device, layout) = (&self.device, &self.entity_bones_layout);
        let make = || buffers.group_with_instances(device, layout, &clumps);
        self.grass.group.get(key, make).clone()
    }
}

fn near(surface: &Surface, eye: Vec3, reach: f32) -> Vec<CellAt> {
    let Some((from, to)) = surface.span else {
        return Vec::new();
    };
    let along =
        |at: f32, from: i32, to: i32| cell_of(at - reach).max(from)..=cell_of(at + reach).min(to);
    let eye = Vec2::new(eye.x, eye.z);
    let away = |(x, z): CellAt| {
        let low = Vec2::new(x as f32, z as f32) * CELL;
        eye.distance(eye.clamp(low, low + CELL))
    };
    let mut cells: Vec<(f32, CellAt)> = along(eye.x, from.0, to.0)
        .flat_map(|x| along(eye.y, from.1, to.1).map(move |z| (x, z)))
        .map(|at| (away(at), at))
        .filter(|&(away, _)| away <= reach)
        .collect();
    cells.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    cells.into_iter().map(|(_, at)| at).collect()
}

fn warn_full() {
    static TOLD: std::sync::Once = std::sync::Once::new();
    TOLD.call_once(|| {
        log::warn!(
            "[Render] more than {MOST_CLUMPS} grass clumps are near the cameras: the farthest \
             are not drawn (lower a GrassRenderer's density or draw distance)"
        );
    });
}

#[cfg(test)]
mod cast_gpu_tests;
#[cfg(test)]
mod gpu_fixture;
#[cfg(test)]
mod gpu_tests;
#[cfg(test)]
mod ground_gpu_tests;
#[cfg(test)]
mod look_gpu_tests;
#[cfg(test)]
mod scatter_tests;
#[cfg(test)]
mod shade_gpu_tests;
#[cfg(test)]
mod thin_gpu_tests;
