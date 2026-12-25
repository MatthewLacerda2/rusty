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

/// Metres along a cell.
const CELL: f32 = 8.0;
/// Cells along each axis, about the camera.
const ACROSS: i32 = 16;
/// Of either kind a cell lists, the brightest.
const LISTED: usize = 32;

/// `staged`: the frame's local lights, no shadow tile given yet.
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

/// Small objects a ray meets glowing, each once.
pub(super) fn glows(scene: &Scene, drawn: &RenderScene, records: &MaterialRecords) -> Vec<Lamp> {
    let layers = camera_layers(scene);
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

/// Of a lamp at the nearest point of the cell, cones left aside; none when it does not reach.
fn at_cell(lamp: &Lamp, lo: Vec3) -> Option<f32> {
    let (at, range) = lamp.light.sphere();
    let far = at.distance(at.clamp(lo, lo + CELL));
    let size = match lamp.radius > 0.0 {
        true => lamp.radius * lamp.radius,
        false => 1.0,
    };
    (far < range).then(|| lamp.light.brightness() * size * rusty_components::falloff(far, range))
}

/// `Cells`' words.
pub(super) fn cells(lamps: &[Lamp], corner: IVec3) -> Vec<u32> {
    let count = (ACROSS * ACROSS * ACROSS) as usize;
    // Lamps, glows.
    let mut found: Vec<[Vec<(f32, u32)>; 2]> = vec![Default::default(); count];
    let last = IVec3::splat(ACROSS - 1);
    for (index, lamp) in (0..).zip(lamps) {
        let (at, range) = lamp.light.sphere();
        let cell = |p: Vec3| (p / CELL).floor().as_ivec3().saturating_sub(corner);
        let (lo, hi) = (
            cell(at - range).max(IVec3::ZERO),
            cell(at + range).min(last),
        );
        for z in lo.z..=hi.z {
            for y in lo.y..=hi.y {
                for x in lo.x..=hi.x {
                    let least = (corner + IVec3::new(x, y, z)).as_vec3() * CELL;
                    if let Some(bright) = at_cell(lamp, least) {
                        let lists = &mut found[((z * ACROSS + y) * ACROSS + x) as usize];
                        lists[usize::from(lamp.radius > 0.0)].push((bright, index));
                    }
                }
            }
        }
    }
    let head = [corner.x, corner.y, corner.z, ACROSS].map(|v| v as u32);
    let mut words = Vec::from(head);
    words.push(CELL.to_bits());
    let mut end = count as u32 + 1;
    words.push(end);
    for lists in &mut found {
        for list in lists {
            if list.len() > LISTED {
                list.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
                list.truncate(LISTED);
            }
            end += list.len() as u32;
        }
        words.push(end);
    }
    words.extend(found.iter().flatten().flatten().map(|&(_, index)| index));
    words
}

/// The lamps a hit may pick from, uploaded where they or the camera's cell changed.
pub(super) struct Lamps {
    held: Option<(Vec<Lamp>, IVec3)>,
    lamps: GrowBuffer,
    cells: GrowBuffer,
}

impl Lamps {
    pub(super) fn new(device: &wgpu::Device) -> Self {
        let storage = |label| GrowBuffer::new(device, label, wgpu::BufferUsages::STORAGE);
        Self {
            held: None,
            lamps: storage("Surface Cache Lamps"),
            cells: storage("Surface Cache Lamp Cells"),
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
        let corner = (eye / CELL).floor().as_ivec3() - ACROSS / 2;
        let same = |(held, at): &(Vec<Lamp>, IVec3)| *at == corner && held == lamps;
        if self.held.as_ref().is_some_and(same) {
            return;
        }
        self.lamps
            .upload(device, queue, bytemuck::cast_slice(lamps));
        let words = cells(lamps, corner);
        self.cells
            .upload(device, queue, bytemuck::cast_slice(&words));
        self.held = Some((lamps.to_vec(), corner));
    }
}

#[cfg(test)]
#[path = "lamps_tests.rs"]
mod tests;
