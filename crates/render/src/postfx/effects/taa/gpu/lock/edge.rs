use glam::Vec3;

use super::super::fixture::renderer;
use super::light::settled;
use super::line::{
    block, lined, mean, pixel, steps, tilt, unlit, view_at, wall, DEPTH, FREE, SCALES,
};
use crate::postfx::effects::taa::params::Rules;
use rusty_scene::Scene;

/// A slab as dark as the wall, 4 % nearer than it, its top edge `below` pixels under the middle of
/// a line `thick` pixels thick and its face `nearer` metres nearer than the line's.
fn slabbed(thick: f32, below: f32, nearer: f32) -> Scene {
    let mut s = lined(thick);
    let size = Vec3::new(20.0, 4.0, 0.02);
    let down = Vec3::new(0.0, -2.0 - below * pixel(), 0.0);
    let at = tilt() * down + Vec3::new(0.0, 0.0, DEPTH + nearer);
    let id = block(&mut s, "Slab", (at, size), unlit(0.02));
    s.world.transform_mut(id).unwrap().rotation = tilt();
    s
}

/// A steady line's light over the wall's, beside a slab, is what it is with no slab there.
fn keeps_its_light(thick: f32, below: f32, nearer: f32) {
    let Some(mut r) = renderer() else { return };
    let (open, beside) = (lined(thick), slabbed(thick, below, nearer));
    for scale in SCALES {
        let mut v = view_at(&r, scale);
        let dark = mean(&steps(&mut r, &mut v, (&wall(), FREE), 2));
        let mut light = |s, rules| settled(&mut r, s, scale, rules).0 - dark;
        let (alone, kept) = (
            light(&open, Rules::default()),
            light(&beside, Rules::default()),
        );
        let lost = light(&beside, FREE);
        eprintln!(
            "[taa] {thick} px at {scale}, a slab {below} px below, {nearer} m nearer: {:.2} of its \
             light alone, {:.2} without locks",
            kept / alone,
            lost / alone
        );
        assert!((kept / alone - 1.0).abs() < 0.1, "at {scale}");
        assert!(lost < 0.7 * alone, "at {scale}, the case loses light");
    }
}

#[test]
fn gpu_a_thin_line_flush_on_a_depth_edge_keeps_its_light() {
    for thick in [0.3, 0.7] {
        keeps_its_light(thick, 0.5 * thick, 0.0);
    }
}

#[test]
fn gpu_a_thin_line_beside_another_surfaces_edge_keeps_its_light() {
    for thick in [0.3, 0.7] {
        keeps_its_light(thick, 1.0, 0.0);
        keeps_its_light(thick, 1.0, 0.3);
    }
}
