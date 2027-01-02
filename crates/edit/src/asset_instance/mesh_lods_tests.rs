use glam::Vec3;

use super::{instantiate_asset, set_generate_mesh_lods, set_lightmap_uv_settings};
use rusty_components::MeshComponent;
use rusty_scene::Scene;

/// Quads a side: past `mesh_lods::MIN_TRIANGLES`.
const CUTS: u32 = 24;

/// Of `count` vertices.
fn gltf(count: u32, skinned: bool) -> String {
    let (rig, skin) = match skinned {
        true => (r#", "JOINTS_0": 4, "WEIGHTS_0": 2"#, r#", "skin": 0"#),
        false => ("", ""),
    };
    let (mut views, mut at) = (Vec::new(), 0);
    for len in [
        12 * count,
        12 * count,
        16 * count,
        128,
        4 * count,
        24 * CUTS * CUTS,
    ] {
        views.push(format!(
            r#"{{"buffer":0,"byteOffset":{at},"byteLength":{len}}}"#
        ));
        at += len;
    }
    format!(
        r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0,1]}}],
"nodes":[{{"mesh":0{skin}}},{{"name":"A","children":[2]}},{{"name":"B"}}],
"meshes":[{{"name":"Sheet","primitives":[{{"indices":5,"attributes":{{"POSITION":0,"NORMAL":1{rig}}}}}]}}],
"skins":[{{"joints":[1,2],"inverseBindMatrices":3}}],
"accessors":[
{{"bufferView":0,"componentType":5126,"count":{count},"type":"VEC3","min":[0,0,0],"max":[{CUTS},{CUTS},0]}},
{{"bufferView":1,"componentType":5126,"count":{count},"type":"VEC3"}},
{{"bufferView":2,"componentType":5126,"count":{count},"type":"VEC4"}},
{{"bufferView":3,"componentType":5126,"count":2,"type":"MAT4"}},
{{"bufferView":4,"componentType":5121,"count":{count},"type":"VEC4"}},
{{"bufferView":5,"componentType":5125,"count":{},"type":"SCALAR"}}],
"bufferViews":[{}],"buffers":[{{"byteLength":{at},"uri":"sheet.bin"}}]}}"#,
        6 * CUTS * CUTS,
        views.join(",")
    )
}

/// A flat sheet `Sheet`, on two joints when `skinned`.
fn sheet(name: &str, skinned: bool) -> String {
    let dir = rusty_test_support::temp::dir().join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (side, mut bin) = (CUTS + 1, Vec::new());
    let count = side * side;
    let mut put = |values: &[f32]| bin.extend(values.iter().flat_map(|v| v.to_le_bytes()));
    (0..count).for_each(|i| put(&[(i % side) as f32, (i / side) as f32, 0.0]));
    (0..count).for_each(|_| put(&[0.0, 0.0, 1.0]));
    (0..count).for_each(|_| put(&[0.5, 0.5, 0.0, 0.0]));
    let identity = glam::Mat4::IDENTITY.to_cols_array();
    put(&[identity, identity].concat());
    (0..count).for_each(|_| bin.extend([0u8, 1, 0, 0]));
    for q in 0..CUTS * CUTS {
        let a = q / CUTS * side + q % CUTS;
        let quad = [a, a + 1, a + side + 1, a, a + side + 1, a + side];
        bin.extend(quad.iter().flat_map(|i| i.to_le_bytes()));
    }
    std::fs::write(dir.join("sheet.bin"), &bin).unwrap();
    let path = dir.join("sheet.gltf");
    std::fs::write(&path, gltf(count, skinned)).unwrap();
    path.to_string_lossy().into_owned()
}

fn levels(mesh: &MeshComponent) -> usize {
    mesh.lods().map_or(0, |lods| lods.levels.len())
}

#[test]
fn the_box_takes_and_gives_levels_to_a_mesh_in_the_scene_and_a_skinned_one_keeps_its_rig() {
    for skinned in [false, true] {
        let path = sheet(&format!("rusty_lods_box_{skinned}"), skinned);
        let mut scene = Scene::new();
        let id = instantiate_asset(&mut scene, &format!("{path}::Sheet"), None, Vec3::ZERO);
        let id = id.unwrap();
        let of = |scene: &Scene| {
            let mesh = scene.world.mesh(id).unwrap();
            let bones = mesh.skeleton.bones.clone();
            (levels(&mesh), mesh.revision, bones)
        };
        let (made, first, bones) = of(&scene);
        assert!(made > 0, "skinned {skinned}: the import makes levels");
        assert_eq!(bones.len(), if skinned { 2 } else { 0 });
        let posed = bones.first().copied().flatten();
        if let Some(bone) = posed {
            scene.world.transform_mut(bone).unwrap().position = Vec3::Y;
        }
        assert_eq!(set_generate_mesh_lods(&mut scene, &path, false), Ok(1));
        let (none, off, _) = of(&scene);
        assert_eq!(none, 0, "skinned {skinned}");
        assert!(off > first, "the renderer uploads it again");
        assert_eq!(set_generate_mesh_lods(&mut scene, &path, false), Ok(0));
        assert_eq!(set_generate_mesh_lods(&mut scene, &path, true), Ok(1));
        let (again, _, kept) = of(&scene);
        assert_eq!((again, kept), (made, bones), "skinned {skinned}");
        if let Some(bone) = posed {
            let at = scene.world.transform(bone).unwrap().position;
            assert_eq!(at, Vec3::Y, "the pose stands");
        }
    }
}

#[test]
fn a_setting_that_changes_no_level_leaves_a_skinned_mesh() {
    let path = sheet("rusty_lods_unwrap", true);
    let mut scene = Scene::new();
    instantiate_asset(&mut scene, &format!("{path}::Sheet"), None, Vec3::ZERO).unwrap();
    let on = rusty_asset::LightmapUvSettings {
        generate: true,
        ..Default::default()
    };
    assert_eq!(set_lightmap_uv_settings(&mut scene, &path, on), Ok(0));
}

/// Its new levels index the new file's vertices.
#[test]
fn a_skinned_mesh_exported_anew_is_taken_whole_and_keeps_its_pose() {
    let path = sheet("rusty_lods_anew", true);
    let mut scene = Scene::new();
    let id = instantiate_asset(&mut scene, &format!("{path}::Sheet"), None, Vec3::ZERO).unwrap();
    let bone = scene.world.mesh(id).unwrap().skeleton.bones[0].unwrap();
    scene.world.transform_mut(bone).unwrap().position = Vec3::Y;
    let bin = std::path::Path::new(&path).with_file_name("sheet.bin");
    let mut bytes = std::fs::read(&bin).unwrap();
    bytes[8..12].copy_from_slice(&(-3.0f32).to_le_bytes());
    std::fs::write(&bin, bytes).unwrap();
    assert_eq!(set_generate_mesh_lods(&mut scene, &path, false), Ok(1));
    let mesh = scene.world.mesh(id).unwrap();
    assert_eq!(levels(&mesh), 0);
    assert!(mesh.vertices.iter().any(|v| v.position[2] == -3.0));
    assert_eq!(mesh.skeleton.bones[0], Some(bone));
    assert_eq!(scene.world.transform(bone).unwrap().position, Vec3::Y);
}
