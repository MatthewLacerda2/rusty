//! A scene's Render Faces reach the bake: `Back` draws, bounces and is lightmapped on its other
//! side, `Both` on either, and a mirrored mesh on the side it is drawn.

use glam::Vec3;

use super::run_tests::{library, panel};
use super::tests::{floor, settings};
use super::*;
use rusty_components::{MaterialAsset, RenderFace, RenderMode};
use rusty_scene::Scene;

/// Two 2 × 4 m runs 1 m up, wound to face down, drawn as `faces`, `glow` when lit.
fn sheet(faces: [RenderFace; 2], mode: RenderMode) -> (Scene, u32) {
    let mut scene = library();
    scene.ambient_intensity = 0.0;
    for (key, face) in ["a", "b"].into_iter().zip(faces) {
        let m = MaterialAsset {
            render_face: face,
            render_mode: mode,
            alpha: 0.5,
            ..scene.materials["glow"].clone()
        };
        scene.materials.insert(key.to_string(), m);
    }
    let id = panel(&mut scene, Some(&["a", "b"]));
    (scene, id)
}

/// How bright the panel's probes read 0.5 m under and over its first run.
fn under_and_over(scene: &Scene) -> (f32, f32) {
    let baked = BakeScene::gather(scene, &|_, _| None);
    let at = [Vec3::new(-1.0, 0.5, 0.0), Vec3::new(-1.0, 1.5, 0.0)];
    let lit = bake_probes(&baked, &settings(), &at, &BakeProgress::default());
    let lit = lit.expect("never cancelled");
    (lit[0].sh.eval(Vec3::Y).x, lit[1].sh.eval(Vec3::NEG_Y).x)
}

#[test]
fn each_face_emits_on_the_side_it_is_drawn() {
    use RenderFace::{Back, Both, Front};
    for mode in [RenderMode::Opaque, RenderMode::Transparent] {
        let lit = |face| under_and_over(&sheet([face; 2], mode).0);
        let (front, back, both) = (lit(Front), lit(Back), lit(Both));
        assert!(front.0 > 0.5 && front.1 == 0.0, "{mode:?} {front:?}");
        assert!(back.1 > 0.5 && back.0 == 0.0, "{mode:?} {back:?}");
        assert!(both.0 > 0.5 && both.1 > 0.5, "{mode:?} {both:?}");
    }
}

#[test]
fn a_mirrored_mesh_emits_on_the_side_it_is_drawn() {
    let lit = |face| {
        let (mut scene, id) = sheet([face; 2], RenderMode::Opaque);
        let mut t = scene.world.transform_mut(id).expect("a transform");
        t.scale.x = -1.0;
        drop(t);
        under_and_over(&scene)
    };
    let (front, back) = (lit(RenderFace::Front), lit(RenderFace::Back));
    assert!(front.0 > 0.5 && front.1 == 0.0, "{front:?}");
    assert!(back.1 > 0.5 && back.0 == 0.0, "{back:?}");
}

#[test]
fn a_back_run_turns_its_own_vertices_and_leaves_its_neighbours() {
    let (scene, _) = sheet([RenderFace::Back, RenderFace::Front], RenderMode::Opaque);
    let mesh = &BakeScene::gather(&scene, &|_, _| None).meshes[0];
    for (k, t) in mesh.indices.chunks_exact(3).enumerate() {
        let want = if k < 2 { Vec3::Y } else { Vec3::NEG_Y };
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| mesh.positions[i as usize]);
        assert!((b - a).cross(c - a).normalize().dot(want) > 0.99, "{k}");
        assert!(t.iter().all(|&i| mesh.normals[i as usize] == want), "{k}");
    }
    let count = mesh.positions.len();
    assert_eq!((count, mesh.normals.len()), (12, count));
    assert_eq!(mesh.lightmap_uvs.len(), count);
}

/// Its texels take the light over it, where its drawn side looks.
#[test]
fn a_back_faced_floor_is_lightmapped_on_its_drawn_side() {
    let lit = |back: bool| {
        let mut mesh = floor();
        if back {
            mesh.turn_to_drawn_side(&[(6, RenderFace::Back)], false);
        }
        let sun = BakeLight {
            shape: LightShape::Directional { direction: Vec3::Y },
            radiance: Vec3::ONE,
            bakes_direct: true,
            mask_channel: None,
        };
        let scene = BakeScene {
            meshes: vec![mesh],
            lights: vec![sun],
            ..Default::default()
        };
        super::tests::mean(&bake(&scene, &settings()), 1)
    };
    assert_eq!(lit(false), 0.0);
    assert!(lit(true) > 0.3, "lit from below");
}

#[test]
fn a_layered_run_takes_its_opaque_layers_face() {
    let (mut scene, id) = sheet([RenderFace::Front; 2], RenderMode::Transparent);
    let both = MaterialAsset {
        render_face: RenderFace::Both,
        ..scene.materials["black"].clone()
    };
    scene.materials.insert("both".to_string(), both);
    let slots = |s: &[&str]| rusty_components::MaterialComponent {
        materials: s.iter().map(|k| k.to_string()).collect(),
    };
    let mut two_sided = |s: &[&str]| {
        scene.world.set_material(id, Some(slots(s)));
        BakeScene::gather(&scene, &|_, _| None).meshes[0].runs[1].two_sided
    };
    assert!(two_sided(&["a", "a", "both"]), "opaque over glass");
    assert!(!two_sided(&["a", "black", "both"]), "the first opaque one");
}
