//! A Scale Factor change on a whole placed by reference, and an open whole's masses.

use glam::Vec3;

use super::{committed, pieces};
use crate::asset_instance::{instantiate_asset, set_model_scale_factor};
use crate::{list_instance_overrides, load_and_instantiate_linked, save_prefab};
use rusty_scene::Scene;

fn follows(scene: &Scene, whole: u32, before: &[(String, Vec3)]) {
    let after = pieces(scene, whole);
    for (name, at) in before {
        let now = after[name].1 - scene.world.world_position(whole);
        assert!(now.abs_diff_eq(*at * 0.01, 1e-6), "{name}: {now} {at}");
    }
}

fn offsets(scene: &Scene, whole: u32) -> Vec<(String, Vec3)> {
    let origin = scene.world.world_position(whole);
    let found = pieces(scene, whole).into_iter();
    found.map(|(n, (_, at))| (n, at - origin)).collect()
}

#[test]
fn a_scale_factor_change_moves_a_referenced_wholes_pieces_with_it() {
    let path = committed("vase.glb", "rusty_3209_rescaled.glb");
    let reference = format!("{path}::Vase");
    let mut author = Scene::new();
    let vase = instantiate_asset(&mut author, &reference, None, Vec3::X).unwrap();
    let prefab = rusty_test_support::temp::dir().join("rusty_3209_rescaled.prefab");
    let prefab = prefab.to_string_lossy().into_owned();
    save_prefab(&author, vase, &prefab).unwrap();

    let mut scene = Scene::new();
    let placed = instantiate_asset(&mut scene, &reference, None, Vec3::Y).unwrap();
    let linked = load_and_instantiate_linked(&mut scene, &prefab, None).unwrap();
    // A piece placed alone is where its author put it.
    let piece = format!("{path}::Vase_BREAK0");
    let alone = instantiate_asset(&mut scene, &piece, None, Vec3::Z).unwrap();
    let before = offsets(&scene, placed);
    assert!(before.iter().any(|(_, at)| at.length() > 0.05));

    set_model_scale_factor(&mut scene, &path, 0.01).unwrap();

    follows(&scene, placed, &before);
    follows(&scene, linked, &before);
    assert_eq!(scene.world.world_position(alone), Vec3::Z);
    let edits = list_instance_overrides(&scene, linked).unwrap();
    assert!(edits.is_empty(), "{edits:?}");
}

#[test]
fn an_open_whole_still_shares_one_kilogram_among_its_pieces() {
    // Three faces of a tetrahedron for the whole: open, and its triangles still sum to a volume.
    let tet = |name: &str, size: f32, first: u32, faces: usize| {
        let corners = [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
        ];
        let mut obj = format!("o {name}\n");
        for c in corners {
            let [x, y, z] = c.map(|v: f32| v * size + 1.0);
            obj += &format!("v {x} {y} {z}\n");
        }
        for f in &[[1, 2, 4], [1, 4, 3], [2, 3, 4], [1, 3, 2]][..faces] {
            let [a, b, c] = f.map(|i| i + first);
            obj += &format!("f {a} {b} {c}\n");
        }
        obj
    };
    let obj = tet("Jar", 0.1, 0, 3) + &tet("Jar_BREAK0", 1.0, 4, 4) + &tet("Jar_BREAK1", 2.0, 8, 4);
    let path = rusty_test_support::temp::dir().join("rusty_3209_open.obj");
    std::fs::write(&path, obj).unwrap();
    let mut scene = Scene::new();
    let reference = format!("{}::Jar", path.display());
    let jar = instantiate_asset(&mut scene, &reference, None, Vec3::ZERO).unwrap();
    let found = pieces(&scene, jar);
    assert!(
        (found["Jar_BREAK0"].0 - 1.0 / 9.0).abs() < 1e-4,
        "{found:?}"
    );
    assert!(
        (found["Jar_BREAK1"].0 - 8.0 / 9.0).abs() < 1e-4,
        "{found:?}"
    );
}
