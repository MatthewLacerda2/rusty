use std::path::{Path, PathBuf};

use glam::Vec3;
use serde_json::{json, Value};

use super::super::{apply_style, Applied};
use crate::asset_instance::instantiate_asset;
use rusty_scene::Scene;

/// A project of its own, with two small styles over one flat graph.
pub struct Project {
    pub root: PathBuf,
}

const GRAPH: &str = r##"{ "resolution": 8,
    "params": { "tile_m": { "type": "number", "default": 1 },
                "wear": { "type": "number", "default": 0 },
                "tint": { "type": "color", "default": "#808080" } },
    "nodes": [{ "id": "c", "op": "constant", "color": { "param": "tint" } }] }"##;

impl Project {
    pub fn new(name: &str) -> Self {
        let root = rusty_test_support::temp::dir().join(format!("style_{name}"));
        std::fs::create_dir_all(&root).unwrap();
        let project = Self { root };
        project.write("flat.graph.json", GRAPH);
        let row = |colors: [&str; 2]| json!({ "graph": "flat.graph.json", "colors": colors });
        let first = json!({ "wear": 0.25, "texels_per_m": 16, "surfaces": {
            "brick": row(["#803020", "#604030"]), "metal": row(["#202020", "#303030"]),
            "glass": "keep" } });
        let mut second = first.clone();
        second["surfaces"]["brick"] = row(["#ffffff", "#eeeeee"]);
        project.write("old.style.json", &first.to_string());
        project.write("new.style.json", &second.to_string());
        project
    }

    /// A third style, `paving`: a floor of slabs laid to fit, named `walk`.
    pub fn paving(&self) {
        let graph = GRAPH.replace(
            "\"wear\":",
            r#""joints": { "type": "bool", "default": true },
               "slab_m": { "type": "number", "default": 1.5, "min": 0.05, "max": 8 }, "wear":"#,
        );
        self.write("slabs.graph.json", &graph);
        let row = json!({ "graph": "slabs.graph.json", "faces": "floor", "units": ["slab_m"],
            "fit": true });
        let style = json!({ "wear": 0, "texels_per_m": 16, "surfaces": { "walk": row } });
        self.write("paving.style.json", &style.to_string());
    }

    pub fn write(&self, name: &str, text: &str) {
        std::fs::write(self.root.join(name), text).unwrap();
    }

    pub fn maps(&self) -> PathBuf {
        self.root.join("assets/textures")
    }

    pub fn apply(&self, scene: &mut Scene, id: u32, style: &str) -> Result<Applied, String> {
        let file = format!("{style}.style.json");
        apply_style(scene, id, &file, &self.root, &self.maps())
    }

    /// A model of one upright face per material, `size` metres each, its UVs in metres.
    pub fn model(&self, name: &str, faces: &[(Value, [f32; 2])]) -> String {
        let (mut bytes, mut accessors, mut views, mut runs) =
            (Vec::<u8>::new(), Vec::new(), Vec::new(), Vec::new());
        let mut push = |rows: &[f32], width: usize, kind: &str| {
            let at = bytes.len();
            rows.iter().for_each(|f| bytes.extend(f.to_le_bytes()));
            views.push(json!({ "buffer": 0, "byteOffset": at, "byteLength": rows.len() * 4 }));
            let of = |pick: fn(f32, f32) -> f32| {
                let lane = |i: usize| rows.iter().skip(i).step_by(width).copied().reduce(pick);
                (0..width).map(lane).collect::<Vec<_>>()
            };
            accessors.push(
                json!({ "bufferView": views.len() - 1, "componentType": 5126,
                "count": rows.len() / width, "type": kind,
                "min": of(f32::min), "max": of(f32::max) }),
            );
            accessors.len() - 1
        };
        for (i, (_, [w, h])) in faces.iter().enumerate() {
            let (w, h, z) = (*w, *h, i as f32);
            let corners = [[0.0, 0.0], [w, 0.0], [w, h], [0.0, 0.0], [w, h], [0.0, h]];
            let at: Vec<f32> = corners.iter().flat_map(|[x, y]| [*x, *y, z]).collect();
            let (at, uv) = (push(&at, 3, "VEC3"), push(&corners.concat(), 2, "VEC2"));
            runs.push(json!({ "attributes": { "POSITION": at, "TEXCOORD_0": uv }, "material": i }));
        }
        let materials: Vec<&Value> = faces.iter().map(|(m, _)| m).collect();
        let doc = json!({ "asset": { "version": "2.0" }, "scenes": [{ "nodes": [0] }],
            "nodes": [{ "name": "Body", "mesh": 0 }],
            "meshes": [{ "name": "Body", "primitives": runs }],
            "materials": materials, "accessors": accessors, "bufferViews": views,
            "buffers": [{ "byteLength": bytes.len(), "uri": format!("{name}.bin") }] });
        std::fs::write(self.root.join(format!("{name}.bin")), &bytes).unwrap();
        self.write(&format!("{name}.gltf"), &doc.to_string());
        let path = self.root.join(format!("{name}.gltf"));
        path.to_string_lossy().into_owned()
    }

    /// A brick wall, a metal frame 6 cm wide and a pane of glass.
    pub fn house(&self, name: &str) -> String {
        let wall = (said("wall", "brick"), [6.0, 5.0]);
        let frame = (said("frame", "metal"), [0.06, 9.0]);
        self.model(name, &[wall, frame, (said("pane", "glass"), [1.0, 1.0])])
    }
}

pub fn said(name: &str, surface: &str) -> Value {
    json!({ "name": name, "extras": { "surface": surface } })
}

/// The model's root, and the child holding its mesh.
pub fn place(scene: &mut Scene, path: &str) -> (u32, u32) {
    let root = instantiate_asset(scene, path, None, Vec3::ZERO).unwrap();
    let mut all = scene.world.self_and_descendants(root);
    let body = all.find(|&id| scene.world.has_mesh(id)).unwrap();
    drop(all);
    (root, body)
}

pub fn worn(scene: &Scene, id: u32) -> Vec<String> {
    let short = |key: &String| match key.split_once("::") {
        Some((_, name)) => format!("::{name}"),
        None => key.clone(),
    };
    let keys = crate::authoring::material::keys(&scene.world, id);
    keys.iter().map(short).collect()
}

pub fn exists(dir: &Path, file: &str) -> bool {
    dir.join(file).is_file()
}

/// Lays a face of `Project::model` flat, its front up.
pub fn lay(scene: &mut Scene, id: u32) {
    let flat = glam::Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
    scene.world.transform_mut(id).unwrap().rotation = flat;
}
