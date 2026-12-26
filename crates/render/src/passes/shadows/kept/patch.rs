use glam::{Mat4, Vec3};

use super::Changed;
use crate::Frustum;

/// Patches past which a layer is drawn again whole.
const MAX_PATCHES: usize = 24;

/// A rectangle of a static layer's texels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::passes::shadows) struct Patch {
    pub from: [u32; 2],
    pub to: [u32; 2],
}

impl Patch {
    /// The texels a box may touch, `None` when the layer's volume misses it.
    fn of(light_space: Mat4, (lo, hi): (Vec3, Vec3), side: u32) -> Option<Self> {
        if !Frustum::from_view_proj(light_space).intersects_aabb(lo, hi) {
            return None;
        }
        let (mut min, mut max) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        for corner in 0..8 {
            let pick = |axis: usize| if corner >> axis & 1 == 0 { lo } else { hi }[axis];
            let at = light_space.project_point3(Vec3::new(pick(0), pick(1), pick(2)));
            (min, max) = (min.min(at), max.max(at));
        }
        // A texel more each way: the box's edge may round into it.
        let texel = |ndc: f32, more: f32| {
            let at = ((ndc * 0.5 + 0.5) * side as f32 + more).clamp(0.0, side as f32);
            at as u32
        };
        let patch = Self {
            from: [texel(min.x, -1.0), texel(-max.y, -1.0)],
            to: [texel(max.x, 2.0), texel(-min.y, 2.0)],
        };
        (patch.area() > 0).then_some(patch)
    }

    fn area(&self) -> u32 {
        let side = |i: usize| self.to[i].saturating_sub(self.from[i]);
        side(0) * side(1)
    }

    fn join(self, other: Self) -> Self {
        let each =
            |f: fn(u32, u32) -> u32, a: [u32; 2], b: [u32; 2]| [f(a[0], b[0]), f(a[1], b[1])];
        Self {
            from: each(u32::min, self.from, other.from),
            to: each(u32::max, self.to, other.to),
        }
    }

    /// The part of the layer's volume that draws into it.
    pub(in crate::passes::shadows) fn volume(&self, light_space: Mat4, side: u32) -> Mat4 {
        let ndc = |at: u32| at as f32 / side as f32 * 2.0 - 1.0;
        let (x0, x1) = (ndc(self.from[0]), ndc(self.to[0]));
        let (y0, y1) = (-ndc(self.to[1]), -ndc(self.from[1]));
        let scale = Vec3::new(2.0 / (x1 - x0), 2.0 / (y1 - y0), 1.0);
        let shift = Vec3::new(-(x0 + x1) / (x1 - x0), -(y0 + y1) / (y1 - y0), 0.0);
        Mat4::from_translation(shift) * Mat4::from_scale(scale) * light_space
    }
}

/// The patches to draw again in a layer, `None` for all of it.
pub(in crate::passes::shadows) fn patches(
    changed: &Changed,
    light_space: Mat4,
    side: u32,
) -> Option<Vec<Patch>> {
    let Changed::Boxes(boxes) = changed else {
        return None;
    };
    let mut patches: Vec<Patch> = Vec::new();
    for &bounds in boxes {
        let Some(mut patch) = Patch::of(light_space, bounds, side) else {
            continue;
        };
        // One tree's levels and parts stand in one place.
        while let Some(at) = patches
            .iter()
            .position(|p| p.join(patch).area() <= p.area() + patch.area())
        {
            patch = patches.swap_remove(at).join(patch);
        }
        patches.push(patch);
    }
    let area: u32 = patches.iter().map(Patch::area).sum();
    let few = patches.len() <= MAX_PATCHES && area <= side * side / 2;
    few.then_some(patches)
}

#[cfg(test)]
#[path = "patch_tests.rs"]
mod tests;
