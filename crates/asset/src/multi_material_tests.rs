//! A mesh with several materials imports as ONE sub-mesh split into material runs, from every
//! format.

use super::{import_file, ImportedAsset, SubMesh};

fn runs(asset: &ImportedAsset, sub: &SubMesh) -> Vec<(std::ops::Range<u32>, String)> {
    let name = |m: Option<usize>| m.map_or("-".into(), |i| asset.materials[i].name.clone());
    sub.ranges
        .iter()
        .map(|r| (r.indices.clone(), name(r.material)))
        .collect()
}

#[test]
fn an_fbx_quad_with_two_materials_is_one_sub_mesh_with_two_runs() {
    let path = rusty_test_support::temp::dir().join("quad.fbx");
    std::fs::write(
        &path,
        include_str!("../../../tests/fixtures/models/embedded_textures.fbx"),
    )
    .unwrap();
    let asset = import_file(&path).unwrap();
    assert_eq!(asset.sub_mesh_ids(), ["Quad"]);
    let quad = asset.sub_mesh("Quad").unwrap();
    assert_eq!(
        runs(&asset, quad),
        [(0..3, "Red".to_string()), (3..6, "Blue".to_string())]
    );
}

const OBJ: &str = "mtllib quad.mtl
o Quad
v 0 0 0
v 1 0 0
v 1 1 0
v 0 1 0
vn 0 0 1
usemtl Red
f 1//1 2//1 3//1
usemtl Blue
f 1//1 3//1 4//1
";

const MTL: &str = "newmtl Red\nKd 1 0 0\nnewmtl Blue\nKd 0 0 1\n";

/// `tobj` splits an object at each `usemtl` into models sharing its name; they are
/// joined back into one sub-mesh, so `quad.obj::Quad` names the whole object.
#[test]
fn an_obj_object_split_by_usemtl_is_one_sub_mesh_with_two_runs() {
    let dir = rusty_test_support::temp::dir();
    std::fs::write(dir.join("quad.obj"), OBJ).unwrap();
    std::fs::write(dir.join("quad.mtl"), MTL).unwrap();
    let asset = import_file(&dir.join("quad.obj")).unwrap();
    assert_eq!(asset.sub_mesh_ids(), ["Quad"]);
    let quad = asset.sub_mesh("Quad").unwrap();
    assert_eq!(quad.indices.len(), 6);
    assert_eq!(
        runs(&asset, quad),
        [(0..3, "Red".to_string()), (3..6, "Blue".to_string())]
    );
}

#[test]
fn a_glb_mesh_of_two_materials_keeps_both_runs_and_names() {
    let json = br#"{"asset":{"version":"2.0"},
        "meshes":[{"name":"Quad","primitives":[
            {"attributes":{"POSITION":0},"material":0},
            {"attributes":{"POSITION":0},"material":1}]}],
        "materials":[{"name":"Red"},{"name":"Blue"}],
        "accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3",
            "min":[0,0,0],"max":[1,1,0]}],
        "bufferViews":[{"buffer":0,"byteLength":36}],
        "buffers":[{"byteLength":36}]}"#;
    let positions = [0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0];
    let bin = positions.iter().flat_map(|f| f.to_le_bytes()).collect();
    let path = rusty_test_support::temp::dir().join("quad.glb");
    let glb = crate::convert::glb::container(json.to_vec(), bin);
    std::fs::write(&path, glb).unwrap();
    let asset = import_file(&path).unwrap();
    let quad = asset.sub_mesh("Quad").unwrap();
    assert_eq!(
        runs(&asset, quad),
        [(0..3, "Red".to_string()), (3..6, "Blue".to_string())]
    );
}
