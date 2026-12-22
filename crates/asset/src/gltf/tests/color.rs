//! glTF `COLOR_0` lands in `Vertex::color` in every form the spec allows, white without it.

use super::import::TRIANGLES;
use crate::gltf::import::import_slice;
use crate::mesh_data::Vertex;
use rusty_test_support::models::{glb, quad_mode_gltf};

const WANT: [[u8; 4]; 4] = [[255, 0, 0, 255], [0, 51, 0, 0], [0, 0, 102, 51], [255; 4]];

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

fn colors(file: &[u8]) -> Vec<[u8; 4]> {
    let asset = import_slice(file).unwrap();
    let vertices = &asset.sub_meshes[0].vertices;
    vertices.iter().map(|v| v.color).collect()
}

#[test]
fn every_form_of_color_0_imports_and_rgb_is_opaque() {
    for (kind, channels) in [("VEC3", 3), ("VEC4", 4)] {
        let wanted = WANT.map(|mut c| {
            c[3] = if channels == 3 { 255 } else { c[3] };
            c
        });
        let flat = WANT.iter().flat_map(|c| &c[..channels]).copied();
        let unorm16 = flat
            .clone()
            .flat_map(|c| (u16::from(c) * 257).to_le_bytes());
        let float = flat
            .clone()
            .flat_map(|c| (f32::from(c) / 255.0).to_le_bytes());
        for (component, bytes) in [
            (5121, flat.clone().collect::<Vec<_>>()),
            (5123, unorm16.collect()),
            (5126, float.collect()),
        ] {
            let got = colors(&quad(component, kind, 4, &bytes));
            assert_eq!(got, wanted, "{kind} of {component}");
        }
    }
}

#[test]
fn a_mesh_without_color_0_or_past_its_end_is_white() {
    let (json, bin) = quad_mode_gltf(TRIANGLES, &[0, 1, 2]);
    let mut doc: serde_json::Value = serde_json::from_str(&json).unwrap();
    doc["buffers"][0].as_object_mut().unwrap().remove("uri");
    assert_eq!(colors(&glb(&doc.to_string(), &bin)), [Vertex::WHITE; 4]);
    let short = colors(&quad(5121, "VEC4", 1, &[9, 9, 9, 9]));
    assert_eq!(short[0], [9; 4]);
    assert_eq!(short[1..], [Vertex::WHITE; 3]);
}

#[test]
fn a_float_out_of_range_is_clamped_and_a_color_0_of_another_shape_refuses_the_file() {
    let bytes: Vec<u8> = [2.0, -1.0, f32::NAN, 1.0]
        .repeat(4)
        .iter()
        .flat_map(|f: &f32| f.to_le_bytes())
        .collect();
    assert_eq!(
        colors(&quad(5126, "VEC4", 4, &bytes)),
        [[255, 0, 0, 255]; 4]
    );
    // The gltf crate's reader panics on these.
    for (component, kind, bytes) in [(5125, "VEC4", 64), (5126, "VEC2", 32)] {
        let err = import_slice(&quad(component, kind, 4, &vec![0; bytes])).unwrap_err();
        assert!(err.to_string().contains("Colors"), "{err}");
    }
}

#[test]
fn a_cooked_load_keeps_the_colours_where_the_unwrap_split_vertices() {
    let dir = rusty_test_support::temp::dir().join("rusty_color_cook");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("quad.glb");
    std::fs::write(&path, quad(5121, "VEC4", 4, WANT.as_flattened())).unwrap();
    let on = crate::lightmap_uv::LightmapUvSettings {
        generate: true,
        ..Default::default()
    };
    crate::sidecar::set_lightmap_uvs(&path, on).unwrap();
    let _ = std::fs::remove_file(crate::cook::fixture::cooked_file(&path));
    let load = || crate::cook::with_writes(true, || crate::import_file(&path).unwrap());
    let (fresh, before) = (load(), crate::cook::cooks());
    let read = load();
    assert_eq!(
        crate::cook::cooks(),
        before,
        "the second load read the cook"
    );
    assert_eq!(read, fresh);
    let corner = |v: &Vertex| v.position[0] as usize + 2 * v.position[1] as usize;
    for v in read.sub_meshes[0].vertices.iter() {
        assert_eq!(v.color, [WANT[0], WANT[1], WANT[3], WANT[2]][corner(v)]);
    }
}
