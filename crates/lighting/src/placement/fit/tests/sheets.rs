//! Surfaces drawn from both sides: a closed one is a solid, an open one has air on each side.

use super::super::closed::closed;
use super::*;
use crate::lightmap::BakeMesh;
use crate::placement::six_levels::shooter;
use rusty_components::{MaterialAsset, MaterialComponent, RenderFace};
use rusty_scene::create::{create_entity, Primitive};

fn draw_both(scene: &mut Scene) {
    let both = MaterialAsset {
        render_face: RenderFace::Both,
        ..Default::default()
    };
    scene.materials.insert("both".to_string(), both);
    for id in scene.world.ids().to_vec() {
        let materials = vec!["both".to_string()];
        (scene.world).set_material(id, Some(MaterialComponent { materials }));
    }
}

fn spots(scene: &Scene) -> Vec<Vec3> {
    FitScene::of(scene).points.iter().map(|p| p.at).collect()
}

#[test]
fn closed_solids_drawn_from_both_sides_are_judged_as_from_one() {
    let mut thick = Scene::new();
    room(&mut thick, Vec3::ZERO);
    // Room to stand in its hollow.
    let (lo, hi) = (Vec3::new(-2.0, -2.2, -2.0), Vec3::new(2.0, 0.0, 2.0));
    block(&mut thick, "Crate", lo, hi);
    for mut scene in [thick, shooter()] {
        let once = spots(&scene);
        draw_both(&mut scene);
        assert!(FitScene::of(&scene).points.len() > 100);
        assert!(spots(&scene) == once, "a point stands elsewhere");
    }
}

#[test]
fn an_open_sheet_is_judged_on_both_its_sides() {
    let mut scene = Scene::new();
    room(&mut scene, Vec3::ZERO);
    let id = create_entity(&mut scene, "Screen", Some(Primitive::Plane));
    if let Some(mut t) = scene.world.transform_mut(id) {
        t.rotation = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
        t.scale = Vec3::splat(0.1);
    }
    scene.world.set_static(id, true);
    draw_both(&mut scene);
    let level = FitScene::of(&scene);
    let beside = |side: f32| {
        let on = |p: &&super::super::Point| {
            p.normal.is_some_and(|n| n.x * side > 0.9) && (p.at.x - 0.05 * side).abs() < 1e-3
        };
        level.points.iter().filter(on).count()
    };
    assert!(beside(1.0) > 0 && beside(-1.0) > 0);
}

/// A unit cube's faces but the last `missing`, its corners split by face as an import's.
fn cube(missing: usize) -> BakeMesh {
    let mut mesh = BakeMesh::default();
    for f in 0..6 - missing {
        let out = Vec3::AXES[f / 2] * if f % 2 == 0 { 0.5 } else { -0.5 };
        let u = Vec3::AXES[(f / 2 + 1) % 3] * 0.5;
        let v = out.cross(u) * 2.0;
        let first = mesh.positions.len() as u32;
        (mesh.positions).extend([out - u - v, out + u - v, out + u + v, out - u + v]);
        (mesh.indices).extend([0, 1, 2, 0, 2, 3].map(|k| first + k));
    }
    mesh
}

#[test]
fn a_surface_is_closed_only_with_no_rim() {
    assert_eq!(closed(&cube(0)), [true; 12]);
    assert_eq!(closed(&cube(1)), [false; 10], "a face missing opens it all");
    assert!(closed(&BakeMesh::default()).is_empty());

    let mut flagged = cube(0);
    let n = flagged.positions.len() as u32;
    let flag = Vec3::new(0.5, 0.5, 3.0);
    flagged.positions.push(flag);
    // On the cube's own edge, then one with no area along that flag's rim.
    let corner = |p: Vec3| flagged.positions.iter().position(|&q| q == p).unwrap() as u32;
    let (a, b) = (
        corner(Vec3::new(0.5, 0.5, 0.5)),
        corner(Vec3::new(0.5, 0.5, -0.5)),
    );
    flagged.indices.extend([a, b, n, n, n, a, b, b, n]);
    let got = closed(&flagged);
    assert!(got[..12].iter().all(|&c| c), "still a solid: {got:?}");
    assert_eq!(got[12..], [false; 3], "the flag has a rim");
}
