//! Names and layouts the breaker doesn't write: LOD levels beside the pieces, mesh data named
//! apart from its object, and pieces under a scaled whole.

use glam::Vec3;

use super::{named, pieces};
use crate::asset_instance::instantiate_asset;
use rusty_scene::Scene;

/// One flat triangle under every node, so no volume: the pieces share the mass evenly.
fn model(file: &str, nodes: &str) -> String {
    let meshes: Vec<_> = ["Cube", "Cube.001", "Cube.002", "Cube.003"]
        .iter()
        .map(|m| format!(r#"{{"name":"{m}","primitives":[{{"attributes":{{"POSITION":0}}}}]}}"#))
        .collect();
    let gltf = format!(
        r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0]}}],
"nodes":[{nodes}],"meshes":[{}],
"accessors":[{{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3",
"min":[0,0,0],"max":[1,1,0]}}],
"bufferViews":[{{"buffer":0,"byteLength":36}}],
"buffers":[{{"byteLength":36,
"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA"}}]}}"#,
        meshes.join(",")
    );
    let path = rusty_test_support::temp::dir().join(file);
    std::fs::write(&path, gltf).unwrap();
    path.to_string_lossy().into_owned()
}

fn spawn(reference: &str) -> Scene {
    let mut scene = Scene::new();
    instantiate_asset(&mut scene, reference, None, Vec3::ZERO).unwrap();
    scene
}

#[test]
fn lod_levels_beside_the_pieces_are_one_group_that_holds_them() {
    let path = model(
        "rusty_3209_lod.gltf",
        r#"{"name":"Root","children":[1,2,3,4]},
{"name":"Jar_LOD0","mesh":0},{"name":"Jar_LOD1","mesh":1},
{"name":"Jar_BREAK0","mesh":2,"translation":[1,0,0]},{"name":"Jar_BREAK1","mesh":3}"#,
    );
    for reference in [path.clone(), format!("{path}::Jar")] {
        let scene = spawn(&reference);
        let group = named(&scene, "Jar");
        let lod = scene.world.lod_group(group).unwrap();
        assert_eq!(lod.levels.len(), 2, "{reference}");
        let off: Vec<_> = (scene.world.children(group).into_iter())
            .filter(|&id| !scene.world.is_active_in_hierarchy(id))
            .collect();
        assert_eq!(off.len(), 2, "{reference}");
        assert!(scene.world.has_breakable(group), "{reference}");
        let solid = |l: &rusty_components::LodLevel| scene.world.has_collider(l.renderers[0]);
        let solid: Vec<_> = lod.levels.iter().map(solid).collect();
        assert_eq!(solid, [true, false], "{reference}: the finest level");
        for id in off {
            assert_eq!(scene.world.rigidbody(id).unwrap().mass, 0.5);
        }
        let moved = named(&scene, "Jar_BREAK0");
        assert_eq!(scene.world.world_position(moved), Vec3::X, "{reference}");
    }
}

#[test]
fn a_whole_is_named_by_its_object_and_places_pieces_in_its_own_space() {
    let path = model(
        "rusty_3209_named.gltf",
        r#"{"name":"Root","children":[1,2]},
{"name":"Jar","mesh":0,"translation":[4,0,0],"scale":[2,2,2]},
{"name":"Jar_BREAK0","mesh":1,"translation":[6,0,0],"scale":[2,2,2]}"#,
    );
    let scene = spawn(&format!("{path}::Jar"));
    let whole = named(&scene, "Jar");
    let found = pieces(&scene, whole);
    assert_eq!(found["Jar_BREAK0"], (1.0, Vec3::X));
    let by_mesh = spawn(&format!("{path}::Cube"));
    assert_eq!(pieces(&by_mesh, named(&by_mesh, "Cube")).len(), 1);
}
