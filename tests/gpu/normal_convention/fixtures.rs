//! The dome's maps and the imported quads.

use crate::temp::{dir, file};
use glam::Vec3;
use rusty::scene::MeshComponent;

/// The dome's height at `(u, v)`: a paraboloid of radius 0.35 of the tile.
fn height(u: f32, v: f32) -> f32 {
    (1.0 - ((u - 0.5).powi(2) + (v - 0.5).powi(2)) / (0.35 * 0.35)).max(0.0)
}

/// The map as another tool exports it: red +u, green up the image (-v).
pub(super) fn gltf_map() -> String {
    let at = |x: i32, y: i32| height((x as f32 + 0.5) / 64.0, (y as f32 + 0.5) / 64.0);
    let img = image::RgbImage::from_fn(64, 64, |x, y| {
        let (x, y) = (x as i32, y as i32);
        let right = (at(x + 1, y) - at(x - 1, y)) * 8.0;
        let up = (at(x, y - 1) - at(x, y + 1)) * 8.0;
        let n = Vec3::new(-right, -up, 1.0).normalize();
        image::Rgb((n * 127.5 + 127.5).to_array().map(|c| c.round() as u8))
    });
    let path = file("rusty_3074_gltf_normal.png");
    img.save(&path).expect("write the map");
    path.to_string_lossy().into_owned()
}

pub(super) fn baked_map() -> String {
    let recipe = serde_json::from_value(serde_json::json!({ "resolution": 64, "output": "n",
        "nodes": [
            { "id": "h", "op": "shape", "kind": "circle", "size": [0.7, 0.7], "profile": "paraboloid" },
            { "id": "n", "op": "bump_to_normal", "strength": 0.25, "inputs": ["h"] },
        ] }))
    .expect("parse the recipe");
    let out = rusty::snyder::evaluate(&recipe).expect("bake");
    let img = image::RgbImage::from_fn(64, 64, |x, y| {
        let p = out.get_wrapped(i64::from(x), i64::from(y));
        image::Rgb([p[0], p[1], p[2]].map(|c| (c * 255.0).round() as u8))
    });
    let path = file("rusty_3074_baked_normal.png");
    img.save(&path).expect("write the map");
    path.to_string_lossy().into_owned()
}

/// A 2×2 quad facing +Z, v down, imported from a `.gltf` with or without `TANGENT`.
pub(super) fn gltf_quad(tangents: bool) -> MeshComponent {
    let positions = [[-1f32, -1., 0.], [1., -1., 0.], [1., 1., 0.], [-1., 1., 0.]];
    let uvs = [[0f32, 1.], [1., 1.], [1., 0.], [0., 0.]];
    let mut bin: Vec<u8> = Vec::new();
    let floats = positions
        .iter()
        .flatten()
        .chain([[0f32, 0., 1.]; 4].iter().flatten());
    // glTF's own: the bitangent `cross(N, T) * w` is +Y here, up the image.
    let floats = floats
        .chain(uvs.iter().flatten())
        .chain([[1f32, 0., 0., 1.]; 4].iter().flatten());
    floats.for_each(|f| bin.extend(f.to_le_bytes()));
    [0u16, 1, 2, 0, 2, 3]
        .iter()
        .for_each(|i| bin.extend(i.to_le_bytes()));
    let tangent = if tangents { r#","TANGENT":3"# } else { "" };
    let name = format!("rusty_3074_quad_{tangents}");
    let json = format!(
        r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0]}}],"nodes":[{{"mesh":0}}],
"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0,"NORMAL":1,"TEXCOORD_0":2{tangent}}},"indices":4}}]}}],
"buffers":[{{"uri":"{name}.bin","byteLength":204}}],
"bufferViews":[{{"buffer":0,"byteLength":48}},{{"buffer":0,"byteOffset":48,"byteLength":48}},
{{"buffer":0,"byteOffset":96,"byteLength":32}},{{"buffer":0,"byteOffset":128,"byteLength":64}},
{{"buffer":0,"byteOffset":192,"byteLength":12}}],
"accessors":[{{"bufferView":0,"componentType":5126,"count":4,"type":"VEC3","min":[-1,-1,0],"max":[1,1,0]}},
{{"bufferView":1,"componentType":5126,"count":4,"type":"VEC3"}},
{{"bufferView":2,"componentType":5126,"count":4,"type":"VEC2"}},
{{"bufferView":3,"componentType":5126,"count":4,"type":"VEC4"}},
{{"bufferView":4,"componentType":5123,"count":6,"type":"SCALAR"}}]}}"#
    );
    std::fs::write(dir().join(format!("{name}.bin")), bin).expect("write the buffer");
    let path = dir().join(format!("{name}.gltf"));
    std::fs::write(&path, json).expect("write the gltf");
    let asset = rusty::asset::import_file(&path).expect("import");
    let sub = &asset.sub_meshes[0];
    let vertices = sub.vertices.to_vec();
    MeshComponent::new("Quad", vertices, sub.indices.to_vec())
}
