//! A scene read back right after its own bake is up to date, also over a model of several
//! sub-meshes: each is its own geometry, so none reads another's cached print.

use glam::Vec3;

use super::super::bake_scene_lightmaps;
use super::super::tests::{quick, scene_path};
use super::tests::lamp;
use rusty_components::LightMode;
use rusty_edit::{load_from_file, save_to_file};
use rusty_scene::Scene;

/// A flat quad and a cube, two sub-meshes of one file.
const MODEL: &str = "o Quad\nv 0 0 0\nv 1 0 0\nv 1 0 1\nv 0 0 1\nvt 0 0\nvt 1 0\nvt 1 1\nvt 0 1\n\
vn 0 1 0\nf 1/1/1 2/2/1 3/3/1 4/4/1\n\
o Cube\nv 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nv 0 0 1\nv 1 0 1\nv 1 1 1\nv 0 1 1\n\
vn 0 0 -1\nvn 0 0 1\nvn 0 -1 0\nvn 0 1 0\nvn -1 0 0\nvn 1 0 0\n\
f 5/1/2 6/2/2 7/3/2 8/4/2\nf 9/1/3 10/2/3 11/3/3 12/4/3\nf 5/1/4 6/2/4 10/3/4 9/4/4\n\
f 8/1/5 7/2/5 11/3/5 12/4/5\nf 5/1/6 9/2/6 12/3/6 8/4/6\nf 6/1/7 7/2/7 11/3/7 10/4/7\n";

fn model_beside(scene_file: &str) -> String {
    let path = std::path::Path::new(scene_file).with_file_name("pair.obj");
    std::fs::write(&path, MODEL).unwrap();
    let on = rusty_asset::LightmapUvSettings {
        generate: true,
        ..Default::default()
    };
    rusty_asset::sidecar::set_lightmap_uvs(&path, on).unwrap();
    path.to_string_lossy().into_owned()
}

#[test]
fn a_scene_with_generated_lightmap_uvs_reads_up_to_date_after_its_own_bake() {
    let path = scene_path("uv_print");
    let model = model_beside(&path);
    let mut scene = Scene::new();
    lamp(&mut scene, Vec3::Y * 3.0, LightMode::Baked);
    for sub in ["Quad", "Cube"] {
        let reference = format!("{model}{}{sub}", rusty_asset::REF_SEPARATOR);
        let at = Vec3::ZERO;
        let id = rusty_edit::asset_instance::instantiate_asset(&mut scene, &reference, None, at)
            .unwrap();
        scene.world.set_static(id, true);
    }
    scene.lighting_settings.lightmaps = quick();
    bake_scene_lightmaps(&mut scene, Some(&path), &quick()).unwrap();
    save_to_file(&scene, &path).unwrap();
    for scene in [&scene, &{
        let mut read = Scene::new();
        load_from_file(&mut read, &path).unwrap();
        read
    }] {
        let out = scene.lighting_out_of_date().summary();
        assert!(out.is_empty(), "up to date after its own bake: {out}");
    }
}
