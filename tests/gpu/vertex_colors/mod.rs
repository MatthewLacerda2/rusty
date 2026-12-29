//! A glTF cube carrying `COLOR_0` (its front one colour, its side another) draws as its
//! material's base colour times the vertex colour where the material asks, lit and unlit; else, as
//! without one, as the material alone.

mod bake;

use glam::Vec3;
use rusty::components::mesh::primitives::generate_box;
use rusty::components::MaterialAsset;
use rusty::dev::capture::CaptureHost;
use rusty::dev::screenshot::capture_into;
use rusty::edit::authoring::{instantiate_asset, material as mat_ops};
use rusty::scene::{Camera, Scene};

const FRONT: [u8; 4] = [255, 102, 26, 255];
/// Its alpha 0, which an Opaque material ignores.
const SIDE: [u8; 4] = [51, 153, 255, 0];
const TINT: [f32; 3] = [0.9, 0.6, 0.8];
const SIZE: (u32, u32) = (96, 64);

/// A unit cube as a `.gltf` and its buffer, faces +Z and +X coloured when `coloured`.
fn cube(coloured: bool) -> String {
    let (vertices, indices) = generate_box(1.0, 1.0, 1.0);
    let n = vertices.len();
    let mut bin: Vec<u8> = Vec::new();
    let floats = vertices.iter().map(|v| v.position);
    for f in floats.chain(vertices.iter().map(|v| v.normal)).flatten() {
        bin.extend_from_slice(&f.to_le_bytes());
    }
    for v in &vertices {
        bin.extend_from_slice(&match v.normal {
            [_, _, z] if z > 0.5 => FRONT,
            [x, _, _] if x > 0.5 => SIDE,
            _ => [255; 4],
        });
    }
    indices
        .iter()
        .for_each(|i| bin.extend_from_slice(&i.to_le_bytes()));
    let color = if coloured { r#", "COLOR_0": 2"# } else { "" };
    let name = if coloured { "coloured" } else { "plain" };
    let json = format!(
        r#"{{ "asset": {{ "version": "2.0" }}, "scene": 0, "scenes": [ {{ "nodes": [0] }} ],
  "nodes": [ {{ "mesh": 0 }} ], "materials": [ {{ "name": "Paint" }} ],
  "meshes": [ {{ "name": "Cube", "primitives": [ {{ "material": 0, "indices": 3,
    "attributes": {{ "POSITION": 0, "NORMAL": 1{color} }} }} ] }} ],
  "accessors": [
    {{ "bufferView": 0, "componentType": 5126, "count": {n}, "type": "VEC3",
      "min": [-0.5, -0.5, -0.5], "max": [0.5, 0.5, 0.5] }},
    {{ "bufferView": 1, "componentType": 5126, "count": {n}, "type": "VEC3" }},
    {{ "bufferView": 2, "componentType": 5121, "normalized": true, "count": {n}, "type": "VEC4" }},
    {{ "bufferView": 3, "componentType": 5125, "count": {i}, "type": "SCALAR" }} ],
  "bufferViews": [
    {{ "buffer": 0, "byteOffset": 0, "byteLength": {a} }},
    {{ "buffer": 0, "byteOffset": {a}, "byteLength": {a} }},
    {{ "buffer": 0, "byteOffset": {b}, "byteLength": {c} }},
    {{ "buffer": 0, "byteOffset": {d}, "byteLength": {e} }} ],
  "buffers": [ {{ "byteLength": {len}, "uri": "cube_{name}.bin" }} ] }}"#,
        i = indices.len(),
        a = n * 12,
        b = n * 24,
        c = n * 4,
        d = n * 28,
        e = indices.len() * 4,
        len = bin.len(),
    );
    std::fs::write(crate::temp::file(&format!("cube_{name}.bin")), bin).unwrap();
    let path = crate::temp::file(&format!("cube_{name}.gltf"));
    std::fs::write(&path, json).unwrap();
    path.to_string_lossy().into_owned()
}

/// The front's and the side's middle pixels, or `None` without an adapter.
fn faces([coloured, asks]: [bool; 2], base_color: Vec3, is_lit: bool) -> Option<[[i32; 3]; 2]> {
    let mut scene = Scene::new();
    let reference = format!("{}::Cube", cube(coloured));
    let id = instantiate_asset(&mut scene, &reference, None, Vec3::ZERO).unwrap();
    let key = mat_ops::keys(&scene.world, id).remove(0);
    let material = MaterialAsset {
        base_color: base_color.to_array(),
        vertex_colors: asks,
        ..MaterialAsset::default()
    };
    scene.materials.insert(key, material);
    // A light's own mesh draws unlit.
    let dark = rusty::components::LightComponent {
        intensity: 0.0,
        ..rusty::scene::create::default_light()
    };
    scene.world.set_light(id, (!is_lit).then_some(dark));
    let cam = Camera::new(Vec3::new(1.5, 0.0, 1.5), -135.0, 0.0);
    let out = crate::temp::file("vertex_colors.png");
    let mut host = CaptureHost::new();
    if !capture_into(&mut host, &scene, &cam, &out, SIZE.0, SIZE.1).expect("capture") {
        return None;
    }
    let img = image::open(&out).unwrap().to_rgb8();
    let at = |x: u32| img.get_pixel(x, SIZE.1 / 2).0.map(i32::from);
    Some([at(SIZE.0 / 2 - 10), at(SIZE.0 / 2 + 10)])
}

fn times(color: [u8; 4]) -> Vec3 {
    let [r, g, b, _] = color.map(f32::from);
    Vec3::from(TINT) * Vec3::new(r, g, b) / 255.0
}

#[test]
fn a_gltf_cubes_vertex_colours_multiply_its_base_colour_only_where_the_material_asks() {
    let tint = Vec3::from(TINT);
    for is_lit in [true, false] {
        let Some(got) = faces([true; 2], tint, is_lit) else {
            eprintln!("[vertex colours] no GPU/software adapter, skipping");
            return;
        };
        let plain = |base| faces([false, true], base, is_lit).expect("an adapter");
        let want = [plain(times(FRONT))[0], plain(times(SIDE))[1]];
        let white = plain(tint);
        eprintln!("[vertex colours] lit {is_lit}: {got:?}, want {want:?}, plain {white:?}");
        for (got, want) in got.iter().zip(&want) {
            let near = got.iter().zip(want).all(|(a, b)| (a - b).abs() <= 1);
            assert!(near, "lit {is_lit}: {got:?} against {want:?}");
        }
        assert_ne!(
            got, white,
            "the plain cube draws its material's colour alone"
        );
        assert_ne!(got[0], got[1], "two colours on one material");
        let ignored = faces([true, false], tint, is_lit).expect("an adapter");
        assert_eq!(ignored, white, "lit {is_lit}: not asked for");
    }
}
