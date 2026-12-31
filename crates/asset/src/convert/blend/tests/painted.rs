//! Vertex colours and shape keys stay in the `.blend`. Needs Blender 5+, so skipped by default
//! (see `tests`).

use super::fixture;
use crate::convert::{converter_for, refresh};
use crate::gltf::import::import_from;
use crate::mesh_data::Vertex;

#[test]
// lint: allow(skip) needs Blender 5+; CI's `blender` job installs it and runs this
#[ignore]
fn a_painted_blend_with_shape_keys_exports_white_basis_shapes() {
    let source = fixture("painted.blend");
    let out = rusty_test_support::temp::dir().join("painted.blend.glb");
    refresh(converter_for(&source).unwrap(), &source, &out).expect("converts");
    let doc = gltf::Gltf::open(&out).expect("the cached .glb reads");
    let mut primitives = doc.meshes().flat_map(|m| m.primitives());
    assert!(primitives.all(|p| {
        let painted = (p.attributes()).any(|(s, _)| matches!(s, gltf::Semantic::Colors(_)));
        !painted && p.morph_targets().len() == 0
    }));

    let asset = import_from(&out, None).expect("its glTF imports");
    let mut meshes = asset.sub_mesh_ids();
    meshes.sort();
    assert_eq!(meshes, ["Arrayed", "Bare", "Plain"]);
    for sub in asset.sub_meshes {
        assert!(sub.vertices.iter().all(|v| v.color == Vertex::WHITE));
        let top = sub.vertices.iter().map(|v| v.position[1]);
        // The key that is on lifts it to 3.
        assert_eq!(top.fold(f32::MIN, f32::max), 1.0, "{}", sub.id);
        let cubes = if sub.id == "Arrayed" { 2 } else { 1 };
        assert_eq!(sub.indices.len(), 36 * cubes, "{}: its modifiers", sub.id);
    }
}
