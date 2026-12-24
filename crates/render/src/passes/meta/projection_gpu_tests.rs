//! A bake hands a `Back` run's normals turned: its maps still project by the mesh's own.

use glam::Vec3;

use super::gpu_tests::{bake, close, named, renderer, sheet};
use rusty_components::{MaterialAsset, RenderFace, UvMapping};
use rusty_lighting::lightmap::Sheet;
use rusty_scene::Scene;

/// White left, black right, on a wall facing +X: a `Back` one draws it where a `Front` one
/// does, its maps and a block's own lookup alike.
#[test]
fn gpu_a_back_wall_draws_its_maps_where_the_camera_does() {
    let Some((mut r, dir)) = renderer("turned") else {
        return;
    };
    bake(&dir, "plain", &[("tint", &[("color", &[1.0; 3])])]);
    bake(&dir, "boosted", &[("emissive_boost", &[])]);
    let path = rusty_test_support::temp::dir().join("rusty_meta_turned.png");
    let halves = |x: u32, _| image::Luma([if x < 32 { 255u8 } else { 0 }]);
    image::GrayImage::from_fn(64, 64, halves)
        .save(&path)
        .unwrap();
    let map = Some(rusty_asset::MapRef::from(path.to_str().unwrap()));
    for shader in ["plain", "boosted"] {
        let mut scene = Scene::new();
        let [front, back] =
            [(RenderFace::Front, 1.0), (RenderFace::Back, -1.0)].map(|(face, n)| {
                let material = MaterialAsset {
                    emissive_map: map.clone(),
                    uv_mapping: UvMapping::Triplanar,
                    render_face: face,
                    ..named(shader)
                };
                let mut wall: Sheet = sheet(&mut scene, material, &[8], [255; 4]);
                for corner in wall.corners.iter_mut().flatten() {
                    corner.position = Vec3::new(0.0, corner.uv.y, corner.uv.x);
                    corner.normal = Vec3::X * n;
                }
                wall
            });
        let drawn = r.draw_meta(&scene, &[front, back]);
        let glows = |d: &[rusty_lighting::lightmap::Drawn]| d.iter().any(|d| d[1].y > 1.0);
        assert!(glows(&drawn[0]), "{shader}: the wall never glows");
        for (&got, &want) in drawn[1].iter().zip(&drawn[0]) {
            close(got, want, shader);
        }
    }
}
