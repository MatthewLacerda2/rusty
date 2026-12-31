//! A file's vertex colours are never read: what a surface looks like is a material's job.

use super::import::TRIANGLES;
use crate::gltf::import::import_slice;
use crate::mesh_data::Vertex;
use rusty_test_support::models::{glb, quad_mode_gltf};

/// A quad with a `COLOR_0` of `count` elements holding `bytes`.
fn quad(component: u32, kind: &str, count: usize, bytes: &[u8]) -> Vec<u8> {
    let (json, mut bin) = quad_mode_gltf(TRIANGLES, &[0, 1, 2, 0, 2, 3]);
    let mut doc: serde_json::Value = serde_json::from_str(&json).unwrap();
    let push = |doc: &mut serde_json::Value, key: &str, value| {
        let list = doc[key].as_array_mut().unwrap();
        list.push(value);
        list.len() - 1
    };
    let view = serde_json::json!({
        "buffer": 0, "byteOffset": bin.len(), "byteLength": bytes.len()
    });
    let view = push(&mut doc, "bufferViews", view);
    let accessor = serde_json::json!({
        "bufferView": view, "componentType": component, "normalized": component != 5126,
        "count": count, "type": kind
    });
    let accessor = push(&mut doc, "accessors", accessor);
    doc["meshes"][0]["primitives"][0]["attributes"]["COLOR_0"] = accessor.into();
    bin.extend_from_slice(bytes);
    let buffer = doc["buffers"][0].as_object_mut().unwrap();
    buffer.remove("uri");
    buffer.insert("byteLength".into(), bin.len().into());
    glb(&doc.to_string(), &bin)
}

#[test]
fn a_mesh_with_color_0_imports_white() {
    let white = |file: &[u8]| {
        let asset = import_slice(file).unwrap();
        let vertices = &asset.sub_meshes[0].vertices;
        vertices.len() == 4 && vertices.iter().all(|v| v.color == Vertex::WHITE)
    };
    let red = [255, 0, 0, 9].repeat(4);
    assert!(white(&quad(5121, "VEC4", 4, &red)));
    // Nor is a malformed one looked at: too few of them, or a type glTF gives no colour.
    assert!(white(&quad(5121, "VEC4", 1, &red[..4])));
    assert!(white(&quad(5125, "VEC4", 4, &[0; 64])));
}
