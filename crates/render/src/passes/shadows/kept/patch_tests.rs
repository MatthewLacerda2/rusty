use glam::camera::rh::proj::directx;

use super::*;
use glam::Vec3;

const SIDE: u32 = 100;

/// Looks down -z on x and y from -10 to 10: a texel is 0.2 m.
fn layer() -> Mat4 {
    directx::orthographic(-10.0, 10.0, -10.0, 10.0, 0.0, 10.0)
}

fn cube(x: f32, y: f32) -> (Vec3, Vec3) {
    let at = Vec3::new(x, y, -5.0);
    (at - 0.5, at + 0.5)
}

fn of(boxes: Vec<(Vec3, Vec3)>) -> Option<Vec<Patch>> {
    patches(&Changed::Boxes(boxes), layer(), SIDE)
}

#[test]
fn a_patch_holds_its_box_and_its_volume_is_the_patch() {
    let patch = of(vec![cube(5.0, 5.0)]).unwrap()[0];
    let (from, to) = (patch.from, patch.to);
    assert!(
        from[0] < 73 && to[0] > 77 && from[1] < 23 && to[1] > 27,
        "{patch:?}"
    );
    assert!(patch.area() < 100, "{patch:?}");
    let volume = patch.volume(layer(), SIDE);
    let corner = |x: u32, y: u32| {
        let world = Vec3::new(x as f32 * 0.2 - 10.0, 10.0 - y as f32 * 0.2, -5.0);
        volume.project_point3(world)
    };
    assert!(corner(from[0], from[1]).abs_diff_eq(Vec3::new(-1.0, 1.0, 0.5), 1e-4));
    assert!(corner(to[0], to[1]).abs_diff_eq(Vec3::new(1.0, -1.0, 0.5), 1e-4));
}

#[test]
fn boxes_in_one_place_are_one_patch_and_one_outside_is_none() {
    let shared = of(vec![cube(5.0, 5.0), cube(-5.0, 0.0), cube(5.1, 5.0)]).unwrap();
    assert_eq!(shared.len(), 2, "{shared:?}");
    assert_eq!(of(vec![cube(30.0, 0.0)]), Some(vec![]));
    assert_eq!(of(vec![]), Some(vec![]));
}

#[test]
fn many_or_large_changes_draw_the_layer_whole() {
    let row = |n: i32| (0..n).map(|i| cube((i % 6) as f32 * 3.0 - 8.0, (i / 6) as f32 * 3.0 - 8.0));
    assert_eq!(of(row(24).collect()).map(|p| p.len()), Some(24));
    assert_eq!(of(row(30).collect()), None);
    assert_eq!(of(vec![(Vec3::splat(-9.0), Vec3::splat(9.0))]), None);
    assert_eq!(patches(&Changed::All, layer(), SIDE), None);
    for nowhere in [None, Some((Vec3::NAN, Vec3::ONE))] {
        let mut changed = Changed::Boxes(Vec::new());
        changed.add(nowhere);
        assert_eq!(changed, Changed::All, "{nowhere:?} may be anywhere");
    }
}
