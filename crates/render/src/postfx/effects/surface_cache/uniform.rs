use glam::{IVec3, Mat4, Vec3};

use super::screen::DIVISOR;
use super::{BLEND, CELL, CELLS, KEEP, RAYS, RINGS, SETTLED, TILE};

/// Mirrors `CacheParams` in `surface_cache/cache.wgsl`.
#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct CacheUniform {
    pub inv_view_proj: [f32; 16],
    pub view_proj: [f32; 16],
    pub eye: [f32; 4],
    pub forward: [f32; 4],
    pub origin: [f32; 4],
    pub corners: [[i32; 4]; RINGS as usize],
    pub grid: [u32; 4],
    pub frame: u32,
    pub keep: u32,
    pub rays: u32,
    pub blend: f32,
    pub screen: [f32; 4],
}

/// What a camera sees the cache by.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Eye {
    pub view_proj: Mat4,
    pub position: Vec3,
    pub forward: Vec3,
}

/// A frame's turn: which pixel of each tile asks. Coprime to a tile's pixels, so each has one
/// turn in `TILE`² frames, neighbours in time far apart in the tile.
const STRIDE: u32 = 37;

/// A ring's least cell: the camera's own is at its middle.
pub(super) fn corner(eye: Vec3, ring: u32) -> IVec3 {
    (eye / size(ring)).floor().as_ivec3() - IVec3::splat(CELLS as i32 / 2)
}

/// Metres along a ring's cell.
pub(super) fn size(ring: u32) -> f32 {
    CELL * (1 << ring) as f32
}

/// Of `cache.wgsl`'s `screen.w`: light bounces for as long as it lasts.
const ALL: f32 = 3.0;

#[cfg(any(test, feature = "dev"))]
thread_local! {
    /// 1 or 2 hold it to as many.
    pub(crate) static BOUNCES: std::cell::Cell<f32> = const { std::cell::Cell::new(ALL) };
}

fn bounces() -> f32 {
    #[cfg(any(test, feature = "dev"))]
    return BOUNCES.get();
    // lint: allow(gpu-default-only) what the switch holds unless a test sets it
    #[cfg(not(any(test, feature = "dev")))]
    ALL
}

/// The candidates across and down a `size` depth.
pub(super) fn grid((w, h): (u32, u32)) -> [u32; 2] {
    [w.div_ceil(TILE), h.div_ceil(TILE)]
}

impl CacheUniform {
    /// `origin`: what the world has moved by since the cache was made.
    pub(super) fn new(
        eye: &Eye,
        origin: Vec3,
        (frame, intensity): (u32, f32),
        size: (u32, u32),
    ) -> Self {
        let [across, down] = grid(size);
        let turn = frame.wrapping_mul(STRIDE) % (TILE * TILE);
        Self {
            inv_view_proj: eye.view_proj.inverse().to_cols_array(),
            view_proj: eye.view_proj.to_cols_array(),
            eye: eye.position.extend(CELL).to_array(),
            forward: eye.forward.normalize().extend(0.0).to_array(),
            origin: origin.extend(0.0).to_array(),
            corners: std::array::from_fn(|ring| {
                let least = corner(eye.position - origin, ring as u32);
                least.extend(CELLS as i32).to_array()
            }),
            grid: [across, down, TILE, turn],
            frame,
            keep: KEEP,
            rays: RAYS,
            blend: BLEND,
            screen: [intensity, DIVISOR as f32, SETTLED, bounces()],
        }
    }
}
