use std::collections::BTreeMap;

use glam::Vec3;

use crate::asset_instance::instantiate_asset;
use crate::serialize::{apply_scene_data, to_scene_data};
use rusty_asset::breaks::volume;
use rusty_components::ColliderShape;
use rusty_scene::Scene;

mod hand_made;
mod moved;
mod rescaled;
mod taken_off;

/// A copy of a committed breakable model, so its sidecar lands in a scratch folder.
pub(super) fn committed(model: &str, scratch: &str) -> String {
    let from = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../games/topple/assets/models")
        .join(model);
    let to = rusty_test_support::temp::dir().join(scratch);
    std::fs::copy(from, &to).unwrap();
    to.to_string_lossy().into_owned()
}

pub(super) fn named(scene: &Scene, name: &str) -> u32 {
    let is = |&&id: &&u32| scene.world.name(id).is_some_and(|n| *n == name);
    let found = scene.world.ids().iter().find(is);
    *found.unwrap_or_else(|| panic!("no entity {name}"))
}

/// Each piece's `(mass, position)` by name, having checked it is off and ready to fall.
pub(super) fn pieces(scene: &Scene, whole: u32) -> BTreeMap<String, (f32, Vec3)> {
    let children = scene.world.children(whole).into_iter();
    children
        .map(|id| {
            let name = scene.world.name(id).unwrap().to_string();
            assert!(!scene.world.is_active_in_hierarchy(id), "{name}");
            let collider = scene.world.collider(id).expect("a piece has a collider");
            let convex = matches!(collider.shape, ColliderShape::Mesh { convex: true, .. });
            assert!(convex, "{name}");
            assert!(scene.world.mesh(id).is_some() && scene.world.material(id).is_some());
            let mass = scene.world.rigidbody(id).expect("a piece has a body").mass;
            (name, (mass, scene.world.world_position(id)))
        })
        .collect()
}

#[test]
fn a_model_imports_as_one_whole_with_its_pieces_off_beneath_it() {
    let path = committed("vase.glb", "rusty_3209_whole.glb");
    let mut scene = Scene::new();
    let at = Vec3::new(2.0, 1.0, 0.0);
    let root = instantiate_asset(&mut scene, &path, None, at).unwrap();
    let [vase] = scene.world.children(root)[..] else {
        panic!("the root holds the whole alone");
    };
    assert_eq!(*scene.world.name(vase).unwrap(), "Vase");
    assert!(scene.world.mesh(vase).is_some() && scene.world.is_active_in_hierarchy(vase));
    assert!(scene.world.rigidbody(vase).is_none());
    assert!(scene.world.has_collider(vase), "a shot reaches it");
    let on = scene.world.breakable(vase).map(|b| b.clone());
    assert_eq!(on, Some(Default::default()));
    let overrides = crate::list_instance_overrides(&scene, root).unwrap();
    assert!(overrides.is_empty(), "{overrides:?}");

    let found = pieces(&scene, vase);
    assert_eq!(found.len(), 10);
    let asset = rusty_asset::imported(std::path::Path::new(&path)).unwrap();
    let whole = volume(asset.sub_mesh("Vase").unwrap());
    let nodes = asset.node_tree();
    for node in nodes.iter().filter(|n| n.name != "Vase") {
        let (mass, position) = found[&node.name];
        let share = volume(asset.sub_mesh(&node.name).unwrap()) / whole;
        assert!(
            (mass - share.max(0.01)).abs() < 1e-4,
            "{}: {mass}",
            node.name
        );
        assert!(position.abs_diff_eq(at + node.translation, 1e-5));
    }
    let total: f32 = found.values().map(|(mass, _)| mass).sum();
    assert!((total - 1.0).abs() < 0.01, "{total}");
}

#[test]
fn the_committed_pieces_are_closed_and_add_up_to_the_whole() {
    for (model, name) in [("vase.glb", "Vase"), ("crate.glb", "Crate")] {
        let path = committed(model, &format!("rusty_3209_closed_{model}"));
        let asset = rusty_asset::imported(std::path::Path::new(&path)).unwrap();
        for sub in &asset.sub_meshes {
            let key = |i: u32| sub.vertices[i as usize].position.map(f32::to_bits);
            let mut edges = BTreeMap::new();
            for t in sub.indices.chunks_exact(3) {
                for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                    *edges.entry((key(a), key(b))).or_insert(0i32) += 1;
                    *edges.entry((key(b), key(a))).or_insert(0i32) -= 1;
                }
            }
            assert!(edges.values().all(|&n| n == 0), "{} is open", sub.id);
        }
        let pieces = asset.sub_meshes.iter().filter(|s| s.id != name);
        assert_eq!(pieces.clone().count(), 10, "{model}");
        let total: f32 = pieces.map(volume).sum();
        let whole = volume(asset.sub_mesh(name).unwrap());
        assert!(
            (total / whole - 1.0).abs() < 1e-4,
            "{model}: {total} {whole}"
        );
    }
}

#[test]
fn a_reference_to_the_whole_brings_its_pieces_and_a_piece_comes_alone() {
    let path = committed("crate.glb", "rusty_3209_reference.glb");
    let mut scene = Scene::new();
    let at = Vec3::new(0.0, 3.0, 0.0);
    let id = instantiate_asset(&mut scene, &format!("{path}::Crate"), None, at).unwrap();
    assert_eq!(pieces(&scene, id).len(), 10);
    let piece = format!("{path}::Crate_BREAK2");
    let alone = instantiate_asset(&mut scene, &piece, None, at).unwrap();
    assert!(scene.world.is_active_in_hierarchy(alone));
    assert!(scene.world.children(alone).is_empty() && scene.world.rigidbody(alone).is_none());
}

#[test]
fn pieces_survive_a_save_and_a_load_and_a_prefab() {
    let path = committed("vase.glb", "rusty_3209_saved.glb");
    for reference in [path.clone(), format!("{path}::Vase")] {
        let mut scene = Scene::new();
        instantiate_asset(&mut scene, &reference, None, Vec3::ZERO).unwrap();
        let before = pieces(&scene, named(&scene, "Vase"));
        assert_eq!(before.len(), 10, "{reference}");

        let data = to_scene_data(&scene);
        let mut loaded = Scene::new();
        apply_scene_data(&mut loaded, data);
        assert_eq!(
            pieces(&loaded, named(&loaded, "Vase")),
            before,
            "{reference}"
        );

        let prefab = crate::extract_prefab(&scene, named(&scene, "Vase")).unwrap();
        let mut placed = Scene::new();
        let root = crate::prefab::instantiate_prefab(&mut placed, &prefab, None);
        assert_eq!(pieces(&placed, root), before, "{reference}");
    }
}
