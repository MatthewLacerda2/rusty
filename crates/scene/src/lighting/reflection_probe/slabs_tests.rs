use glam::{Quat, Vec3};

use super::super::ReflectionProbeSet;
use super::prepared_tests::{agrees_over, mixed};

#[test]
fn hundreds_of_probes_agree_and_only_the_near_ones_are_tried() {
    let mut set = ReflectionProbeSet::new();
    for k in 0..300 {
        let at = Vec3::new((k % 20) as f32 * 5.0, 0.0, (k / 20) as f32 * 5.0) - 40.0;
        let i = set.add(at, Vec3::new(3.0, 2.0, 2.0));
        set.edit(i, |p| p.rotation = Quat::from_rotation_y(k as f32));
    }
    agrees_over(&set, Vec3::new(5.0, -40.0, -5.0), 60.0, 20);
    let tried = set.prepared().slabs.near(set.probes[150].position).count();
    assert!((1..20).contains(&tried), "{tried} of 300");
}

#[test]
fn a_probe_with_no_finite_reach_is_tried_everywhere() {
    let mut set = mixed();
    set.probes[5].box_max.x = f32::INFINITY;
    agrees_over(&set, Vec3::new(4_000.0, 3.0, -700.0), 9.0, 4);
}
