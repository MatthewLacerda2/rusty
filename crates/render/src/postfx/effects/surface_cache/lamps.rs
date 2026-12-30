use std::collections::BTreeMap;

use glam::{IVec3, Vec3};

use crate::clusters::LocalLight;
use crate::gpu::grow_buffer::GrowBuffer;
use crate::passes::shadows::local_light_ids;
use crate::rays::camera_layers;
use crate::scene::{MaterialRecords, RenderScene};
use rusty_core::color::luminance;
use rusty_scene::Scene;

/// Mirrors `Lamp` in `surface_cache/lamps.wgsl`.
#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct Lamp {
    pub light: LocalLight,
    pub id: u32,
    pub casts: u32,
    pub radius: f32,
    pub spare: u32,
}

/// Metres along a first level's cell.
const CELL: f32 = 8.0;
/// Past its patches', cells grow.
const REACH: f32 = 128.0;
/// Each of cells twice as long.
const LEVELS: usize = 2;
/// Cells along each axis.
const ACROSS: i32 = 16;
/// Of either kind a cell lists.
const LISTED: usize = 32;

/// `staged`: no shadow tile given yet.
pub(super) fn of(scene: &Scene, staged: Vec<(LocalLight, bool)>) -> Vec<Lamp> {
    let ids = local_light_ids(scene, false);
    let lamps = staged.into_iter().zip(ids);
    let lamps = lamps.filter(|((light, _), _)| light.range > 0.0 && light.brightness() > 0.0);
    lamps
        .map(|((light, casts), id)| Lamp {
            light,
            id,
            casts: casts.into(),
            radius: 0.0,
            spare: 0,
        })
        .collect()
}

/// Metres from its middle: rays meet a wider glow often enough.
const SMALL: f32 = 1.0;
/// Metres.
const FARTHEST: f32 = 64.0;

/// Small glowing objects a ray meets, once. `movers`: the mask the moving ones are traced on.
pub(super) fn glows(
    scene: &Scene,
    (drawn, records): (&RenderScene, &MaterialRecords),
    movers: u32,
) -> Vec<Lamp> {
    let still = camera_layers(scene);
    let mut found = BTreeMap::new();
    for (name, material) in scene.materials.iter() {
        if !glowing(&material.emissive) {
            continue;
        }
        for id in drawn.users_of_name(name) {
            if found.contains_key(&id) {
                continue;
            }
            let Some(object) = drawn.object(id) else {
                continue;
            };
            let Some((lo, hi)) = object.bounds else {
                continue;
            };
            let radius = lo.distance(hi) / 2.0;
            if !(radius > 0.0 && radius <= SMALL) {
                continue;
            }
            let layers = if object.is_static { still } else { movers };
            let lit = crate::rays::lit_records(object, layers, &drawn.ray_meshes);
            let colors = lit.into_iter().map(|record| {
                let [r, g, b, _] = records.table().get(record).emissive;
                [r, g, b]
            });
            let colors = colors.filter(glowing);
            let Some(color) = colors.max_by(|a, b| luminance(*a).total_cmp(&luminance(*b))) else {
                continue;
            };
            // To a thousandth of its glow.
            let range = (luminance(color).sqrt() * radius * 30.0).min(FARTHEST);
            let glow = glow((lo + hi) / 2.0, color, (radius, range), object.slot);
            found.insert(id, glow);
        }
    }
    found.into_values().collect()
}

fn glowing(color: &[f32; 3]) -> bool {
    let bright = luminance(*color);
    bright > 0.0 && bright.is_finite()
}

fn glow(at: Vec3, color: [f32; 3], (radius, range): (f32, f32), slot: u32) -> Lamp {
    let light = LocalLight {
        position: at.to_array(),
        range,
        color,
        intensity: 1.0,
        ..bytemuck::Zeroable::zeroed()
    };
    Lamp {
        light,
        id: slot,
        casts: 0,
        radius,
        spare: 0,
    }
}

/// At the cell's nearest point, cones left aside.
fn at_cell(lamp: &Lamp, lo: Vec3, size: f32) -> Option<f32> {
    let (at, range) = lamp.light.sphere();
    let far = at.distance(at.clamp(lo, lo + size));
    let area = match lamp.radius > 0.0 {
        true => lamp.radius * lamp.radius,
        false => 1.0,
    };
    (far < range).then(|| lamp.light.brightness() * area * rusty_components::falloff(far, range))
}

/// `lamps.wgsl`'s `LAMPS`, `GLOWS`.
type Lists = [Vec<(f32, u32)>; 2];

fn fitted(reach: f32) -> f32 {
    CELL * (reach / REACH).max(1.0)
}

fn size(cell: f32, level: usize) -> f32 {
    cell * (1 << level) as f32
}

/// By level, the least cell.
fn corners(eye: Vec3, cell: f32) -> [IVec3; LEVELS] {
    std::array::from_fn(|level| (eye / size(cell, level)).floor().as_ivec3() - ACROSS / 2)
}

fn level(lamps: &[Lamp], corner: IVec3, size: f32) -> Vec<Lists> {
    let count = (ACROSS * ACROSS * ACROSS) as usize;
    let mut found: Vec<Lists> = vec![Default::default(); count];
    let last = IVec3::splat(ACROSS - 1);
    for (index, lamp) in (0..).zip(lamps) {
        let (at, range) = lamp.light.sphere();
        let cell = |p: Vec3| (p / size).floor().as_ivec3().saturating_sub(corner);
        let (lo, hi) = (
            cell(at - range).max(IVec3::ZERO),
            cell(at + range).min(last),
        );
        for z in lo.z..=hi.z {
            for y in lo.y..=hi.y {
                for x in lo.x..=hi.x {
                    let least = (corner + IVec3::new(x, y, z)).as_vec3() * size;
                    if let Some(bright) = at_cell(lamp, least, size) {
                        let lists = &mut found[((z * ACROSS + y) * ACROSS + x) as usize];
                        lists[usize::from(lamp.radius > 0.0)].push((bright, index));
                    }
                }
            }
        }
    }
    found
}

/// As `sphere_of` reads it.
fn sphere(lamp: &Lamp) -> [u32; 4] {
    let ([x, y, z], range) = (lamp.light.position, lamp.light.range);
    let reach = if lamp.radius > 0.0 {
        lamp.radius
    } else {
        range
    };
    [x, y, z, reach].map(f32::to_bits)
}

/// `Cells`' words.
fn cells(lamps: &[Lamp], corners: [IVec3; LEVELS], cell: f32) -> Vec<u32> {
    let levels = corners.into_iter().enumerate();
    let mut found: Vec<Lists> = levels
        .flat_map(|(at, corner)| level(lamps, corner, size(cell, at)))
        .collect();
    let head = corners.into_iter().flat_map(|c| [c.x, c.y, c.z, ACROSS]);
    let mut words: Vec<u32> = head.map(|v| v as u32).collect();
    let first = 4 * lamps.len() as u32;
    words.extend([cell.to_bits(), first, 0, 0]);
    words.extend(lamps.iter().flat_map(sphere));
    let mut end = first + 2 * found.len() as u32 + 1;
    words.push(end);
    for lists in &mut found {
        for list in lists {
            if list.len() > LISTED {
                list.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
                list.truncate(LISTED);
            }
            end += list.len() as u32;
            words.push(end);
        }
    }
    words.extend(found.iter().flatten().flatten().map(|&(_, index)| index));
    words
}

/// The lamps a hit may pick from.
pub(super) struct Lamps {
    held: Option<(Vec<Lamp>, [IVec3; LEVELS])>,
    lamps: GrowBuffer,
    cells: GrowBuffer,
    cell: f32,
}

impl Lamps {
    pub(super) fn new(device: &wgpu::Device, reach: f32) -> Self {
        let storage = |label| GrowBuffer::new(device, label, wgpu::BufferUsages::STORAGE);
        Self {
            held: None,
            lamps: storage("Surface Cache Lamps"),
            cells: storage("Surface Cache Lamp Cells"),
            cell: fitted(reach),
        }
    }

    pub(super) fn buffers(&self) -> [wgpu::Buffer; 2] {
        [self.lamps.buffer().clone(), self.cells.buffer().clone()]
    }

    pub(super) fn refresh(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        lamps: &[Lamp],
        eye: Vec3,
    ) {
        let corners = corners(eye, self.cell);
        let same = |(held, at): &(Vec<Lamp>, [IVec3; LEVELS])| *at == corners && held == lamps;
        if self.held.as_ref().is_some_and(same) {
            return;
        }
        self.lamps
            .upload(device, queue, bytemuck::cast_slice(lamps));
        let words = cells(lamps, corners, self.cell);
        self.cells
            .upload(device, queue, bytemuck::cast_slice(&words));
        self.held = Some((lamps.to_vec(), corners));
    }
}

#[cfg(test)]
#[path = "lamps_tests.rs"]
mod tests;
