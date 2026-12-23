//! Test hooks: `render::rays::bake`'s tests hold the GPU tree to these rays.

use glam::Vec3;

use super::super::input::BakeScene;
use super::Rays;

#[doc(hidden)]
pub type CastAnswer = (Option<(usize, f32)>, bool, bool, f32);

/// Per ray (origin, direction, `t_min`, `t_max`): the closest seen triangle and its distance,
/// whether a blocking triangle and a seen one stand in the way, and the red the panes leave.
#[doc(hidden)]
pub fn cast(scene: &BakeScene, rays: &[(Vec3, Vec3, f32, f32)]) -> Vec<CastAnswer> {
    let rays_of = Rays::of(scene);
    let one = |&(o, d, t_min, t_max): &(Vec3, Vec3, f32, f32)| {
        let closest = rays_of.closest(o, d, t_min, t_max).map(|h| {
            let t = &rays_of.tris[h.tri];
            let at = t.a + t.e1 * h.u + t.e2 * h.v;
            (h.tri, (at - o).dot(d) / d.length_squared())
        });
        let range = (t_min, t_max);
        let blocked = rays_of.occluded_by(o, d, range, |i| rays_of.tris[i].blocks);
        let hidden = rays_of.occluded_by(o, d, range, |i| rays_of.tris[i].seen);
        (closest, blocked, hidden, rays_of.filtered(o, d, range).x)
    };
    rays.iter().map(one).collect()
}
