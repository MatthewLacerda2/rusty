use glam::camera::rh::{proj::directx, view::look_to_mat4};
use glam::{Mat4, Vec3};

use super::slots::ShadowSlots;
use super::view::Frame;
use crate::clusters::{LocalLight, MAX_VISIBLE_LIGHTS};
use crate::Frustum;

/// Texels a side of the largest tile.
pub(crate) const MAX_TILE: u32 = 512;
/// The smallest tile, and the packing grid's cell.
pub(crate) const MIN_TILE: u32 = 128;
/// Every light a camera shades, all points.
pub(crate) const MAX_TILES: usize = MAX_VISIBLE_LIGHTS * CUBE_FACES.len();
/// In `common.wgsl`'s `local_shadow_tile` face order: change both together.
const CUBE_FACES: [(Vec3, Vec3); 6] = [
    (Vec3::X, Vec3::NEG_Y),
    (Vec3::NEG_X, Vec3::NEG_Y),
    (Vec3::Y, Vec3::Z),
    (Vec3::NEG_Y, Vec3::NEG_Z),
    (Vec3::Z, Vec3::NEG_Y),
    (Vec3::NEG_Z, Vec3::NEG_Y),
];
/// Degrees; a perspective view stops before 180.
const MAX_SPOT_FOV: f32 = 170.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Tile {
    pub view_proj: Mat4,
    pub origin: [u32; 2],
    pub size: u32,
    pub texel: f32,
    /// The light's world position; picks its casters' PVS row.
    pub light: Vec3,
    /// False for a shadowmasked tile; keyed by the static cache, so a mode change re-bakes.
    pub statics: bool,
}

#[derive(Debug, Default)]
pub(crate) struct AtlasPlan {
    pub tiles: Vec<Tile>,
    pub shadows: Vec<(usize, u32)>,
    pub dropped: u32,
    pub resizing: bool,
}

impl AtlasPlan {
    pub(super) fn add(
        &mut self,
        (light, l): (usize, &LocalLight),
        origins: &[[u32; 2]],
        size: u32,
    ) {
        self.shadows.push((light, self.tiles.len() as u32));
        let texel = texel_at_one_metre(l, size);
        for (view_proj, &origin) in light_views(l).into_iter().zip(origins) {
            self.tiles.push(Tile {
                view_proj,
                origin,
                size,
                texel,
                light: Vec3::from(l.position),
                statics: true,
            });
        }
    }

    pub(crate) fn texels(&self) -> u64 {
        self.tiles.iter().map(|t| u64::from(t.size).pow(2)).sum()
    }
}

pub(super) struct Candidate {
    pub light: usize,
    pub importance: f32,
    pub size: u32,
    pub want: f32,
}

/// Keeps no earlier tile, as a bake capture plans, so it never moves the live tiles.
pub(crate) fn plan(frame: &Frame) -> AtlasPlan {
    let ids: Vec<u32> = (0..frame.lights.len() as u32).collect();
    let frame = Frame {
        ids: &ids,
        ..*frame
    };
    ShadowSlots::default().plan(None, &frame, |_| true)
}

pub(super) fn candidates(frame: &Frame) -> Vec<Candidate> {
    let frustum = Frustum::from_view_proj(frame.view_proj);
    ranked(frame, |light| {
        let (center, r) = light.sphere();
        frustum.intersects_aabb(center - Vec3::splat(r), center + Vec3::splat(r))
    })
}

pub(super) fn ranked(frame: &Frame, seen: impl Fn(&LocalLight) -> bool) -> Vec<Candidate> {
    let mut candidates: Vec<Candidate> = (frame.lights)
        .iter()
        .enumerate()
        .filter(|(_, (light, casts))| *casts && light.range > 0.0 && light.intensity > 0.0)
        .filter(|(_, (light, _))| seen(light))
        .filter(|(_, (light, _))| frame.distance(light) < frame.reach.draws)
        .map(|(i, (light, _))| candidate(i, light, frame.eye))
        .collect();
    // Ties break by light index: a deterministic plan.
    candidates.sort_by(|a, b| (b.importance.total_cmp(&a.importance)).then(a.light.cmp(&b.light)));
    candidates
}

pub(crate) fn wanted_texels(frame: &Frame) -> u64 {
    let tile = |c: &Candidate| faces(&frame.lights[c.light].0) as u64 * u64::from(c.size).pow(2);
    ranked(frame, |_| true).iter().map(tile).sum()
}

fn candidate(light: usize, l: &LocalLight, eye: Vec3) -> Candidate {
    let distance = eye.distance(l.sphere().0).max(1e-3);
    let coverage = (l.range / distance).min(1.0);
    let want = MAX_TILE as f32 * coverage;
    let size = prev_power_of_two(want as u32).clamp(MIN_TILE, MAX_TILE);
    Candidate {
        light,
        importance: coverage * l.intensity,
        size,
        want,
    }
}

fn prev_power_of_two(n: u32) -> u32 {
    match n {
        0 => 0,
        n => 1 << (31 - n.leading_zeros()),
    }
}

pub(super) fn faces(light: &LocalLight) -> u32 {
    if light.one_frustum() {
        1
    } else {
        6
    }
}

/// Metres: near enough for a light by a wall, at most half its range.
fn near_plane(light: &LocalLight) -> f32 {
    0.05_f32.min(light.range * 0.5)
}

fn spot_fov(light: &LocalLight) -> f32 {
    (2.0 * light.outer_cone.clamp(-1.0, 1.0).acos()).min(MAX_SPOT_FOV.to_radians())
}

pub(crate) fn light_views(light: &LocalLight) -> Vec<Mat4> {
    let position = Vec3::from(light.position);
    let (near, far) = (near_plane(light), light.range.max(near_plane(light) * 2.0));
    if light.one_frustum() {
        let dir = Vec3::from(light.direction);
        let up = if dir.y.abs() > 0.99 { Vec3::Z } else { Vec3::Y };
        // lint: allow(depth-direction) a shadow map keeps ordinary depth, its own short range
        let proj = directx::perspective(spot_fov(light), 1.0, near, far);
        return vec![proj * look_to_mat4(position, dir, up)];
    }
    // lint: allow(depth-direction) a shadow map keeps ordinary depth, its own short range
    let proj = directx::perspective(std::f32::consts::FRAC_PI_2, 1.0, near, far);
    CUBE_FACES
        .iter()
        .map(|&(dir, up)| proj * look_to_mat4(position, dir, up))
        .collect()
}

pub(super) fn texel_at_one_metre(light: &LocalLight, size: u32) -> f32 {
    let fov = if light.one_frustum() {
        spot_fov(light)
    } else {
        std::f32::consts::FRAC_PI_2
    };
    2.0 * (fov * 0.5).tan() / size as f32
}
