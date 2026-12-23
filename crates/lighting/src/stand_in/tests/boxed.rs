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
fn flat_tiles_merge_into_a_flat_sheet_with_no_empty_triangle() {
    let mut scene = Scene::new();
    for i in 0..100 {
        let id = create_entity(&mut scene, "Tile", Some(Primitive::Plane));
        scene.world.set_static(id, true);
        let at = Vec3::new((i % 10) as f32, 0.0, (i / 10) as f32) * 10.0;
        scene.world.transform_mut(id).expect("made").position = at;
    }
    let g = made(&scene).expect("a stand-in");
    assert!(triangles(&g) <= read(&scene).meshes.len() * 2);
    assert_eq!(bounds(&g).0.y, bounds(&g).1.y);
    for t in g.indices.chunks_exact(3) {
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| g.vertices[i as usize].position);
        assert!((b - a).cross(c - a).length() > 0.0, "an empty triangle");
    }
}
