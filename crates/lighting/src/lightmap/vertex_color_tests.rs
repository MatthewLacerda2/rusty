//! A mesh's vertex colours multiply its runs' albedo where a ray hits, as the renderer draws.

use glam::Vec3;

use super::run_tests::panel;
use super::tests::{floor, settings, sun, wall};
use super::*;
use rusty_scene::Scene;

/// The floor's mean light off a wall of `albedo` and `colors`, the sun on the wall alone.
fn bounced(albedo: Vec3, colors: Vec<[u8; 4]>) -> Vec3 {
    let mut wall = wall();
    (wall.runs[0].albedo, wall.colors) = (albedo, colors);
    let scene = BakeScene {
        meshes: vec![floor(), wall],
        lights: vec![sun(false)],
        ..Default::default()
    };
    let maps = bake(&scene, &settings());
    let map = maps.iter().find(|m| m.entity == 1).expect("baked");
    let texels = map.texels();
    let sum: Vec3 = texels.iter().map(|t| Vec3::new(t.x, t.y, t.z)).sum();
    sum / texels.len() as f32
}

#[test]
fn a_vertex_colour_bounces_as_the_same_albedo_and_multiplies_it() {
    let colour = Vec3::new(204.0, 102.0, 51.0) / 255.0;
    let paint = vec![[204, 102, 51, 0]; 4];
    let half = Vec3::splat(0.5);
    let albedo = bounced(half * colour, Vec::new());
    let vertex = bounced(half, paint);
    assert!(albedo.min_element() > 1e-3, "the wall bounces: {albedo}");
    assert!(
        (vertex - albedo).abs().max_element() < 1e-4 * albedo.max_element(),
        "{vertex} against {albedo}"
    );
}

#[test]
fn a_hit_between_two_colours_bounces_their_blend() {
    // Red along the wall's near edge, green along its far one.
    let (red, green) = ([255, 0, 0, 255], [0, 255, 0, 255]);
    let light = bounced(Vec3::ONE, vec![red, green, green, red]);
    assert!(light.x > 1e-3 && light.y > 1e-3, "{light}");
    assert_eq!(light.z, 0.0);
}

#[test]
fn a_gather_carries_a_meshs_colours_and_none_for_a_white_one() {
    let mut scene = Scene::new();
    let id = panel(&mut scene, None);
    let gathered = |scene: &Scene| BakeScene::gather(scene, &|_, _| None).meshes[0].clone();
    assert!(gathered(&scene).colors.is_empty());
    let mut mesh = scene.world.mesh_mut(id).unwrap();
    let painted: Vec<_> = (0..).zip(mesh.vertices.iter()).collect();
    let painted: Vec<_> = (painted.into_iter())
        .map(|(i, v)| v.with_color([i, 2, 3, 4]))
        .collect();
    mesh.vertices = painted.into();
    drop(mesh);
    let want: Vec<[u8; 4]> = (0..8).map(|i| [i, 2, 3, 4]).collect();
    assert_eq!(gathered(&scene).colors, want);
}
