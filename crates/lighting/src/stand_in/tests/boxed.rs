//! The boxes parts are merged into.

use rusty_scene::create::{create_entity, Primitive};

use super::*;

#[test]
fn two_boxes_on_one_box_s_budget_are_the_box_around_them() {
    let mut scene = Scene::new();
    block(&mut scene, "Near", Vec3::ZERO, Vec3::ONE);
    block(&mut scene, "Far", Vec3::splat(3.0), Vec3::splat(5.0));
    let g = made(&scene).expect("a stand-in");
    assert_eq!(triangles(&g), 12);
    assert_eq!(bounds(&g), (Vec3::ZERO, Vec3::splat(5.0)));
    for t in g.indices.chunks_exact(3) {
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| g.vertices[i as usize].position);
        let out = (a + b + c) / 3.0 - Vec3::splat(2.5);
        assert!((b - a).cross(c - a).dot(out) > 0.0, "a face looks in");
    }
}

#[test]
fn a_floor_of_tiles_stays_flat_and_has_no_hole() {
    let mut scene = Scene::new();
    for i in 0..100 {
        let id = create_entity(&mut scene, "Tile", Some(Primitive::Plane));
        scene.world.set_static(id, true);
        let mut t = scene.world.transform_mut(id).expect("made");
        t.position = Vec3::new((i % 10) as f32, 0.0, (i / 10) as f32) * 10.0;
        t.scale = Vec3::splat(10.0);
    }
    let g = made(&scene).expect("a stand-in");
    assert!(triangles(&g) <= 12);
    for i in 0..100 {
        let at = ((i % 10) as f32 * 10.0 + 1.0, (i / 10) as f32 * 10.0 + 2.0);
        assert_eq!(height_at(&g, at.0, at.1), 0.0, "a hole at {at:?}");
    }
    assert!(g.vertices.iter().all(|v| v.normal.y.abs() == 1.0));
}
