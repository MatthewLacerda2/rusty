//! A clump's mesh and material are library entries like any other's: saved, renamed, refused a
//! delete.

use rusty::components::mesh::MeshData;
use rusty::components::{GrassMask, GrassRendererComponent, MaterialAsset};
use rusty::edit::authoring::material::{delete_asset, users};
use rusty::scene::Scene;

fn grown() -> (Scene, u32) {
    let mut scene = Scene::new();
    let id = scene.add_entity("Ground".to_string());
    let grass = GrassRendererComponent::default();
    scene.world.set_grass_renderer(id, Some(grass));
    (scene, id)
}

fn tuft() -> MeshData {
    MeshData {
        positions: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        indices: vec![0, 1, 2],
        ..Default::default()
    }
}

#[test]
fn a_save_holds_the_settings_alone_and_the_library_entries_they_name() {
    let (mut scene, id) = grown();
    scene.define_mesh("tuft", tuft()).unwrap();
    scene
        .materials
        .insert("blades".into(), MaterialAsset::default());
    let grass = GrassRendererComponent {
        mesh: Some("tuft".into()),
        material: Some("blades".into()),
        mask: GrassMask::VertexColor,
        seed: 3,
        ..Default::default()
    };
    scene.world.set_grass_renderer(id, Some(grass.clone()));
    let path = crate::temp::dir().join(format!("grass_{}.scene", std::process::id()));
    let path = path.to_string_lossy().into_owned();
    rusty::edit::save_to_file(&scene, &path).unwrap();
    let mut loaded = Scene::new();
    rusty::edit::load_from_file(&mut loaded, &path).unwrap();
    let _ = std::fs::remove_file(&path);
    let read = loaded.world.grass_renderer(id).map(|g| g.clone());
    assert_eq!(read, Some(grass));
    assert!(loaded.meshes.contains_key("tuft"));
    assert!(loaded.materials.contains_key("blades"));
}

#[test]
fn a_clumps_mesh_and_material_are_in_use_until_forced_off() {
    let (mut scene, id) = grown();
    scene.define_mesh("tuft", tuft()).unwrap();
    scene
        .materials
        .insert("blades".into(), MaterialAsset::default());
    let mut grass = scene.world.grass_renderer_mut(id).unwrap();
    (grass.mesh, grass.material) = (Some("tuft".into()), Some("blades".into()));
    drop(grass);
    assert_eq!(scene.mesh_users("tuft"), vec![id]);
    assert_eq!(users(&scene, "blades").len(), 1);
    assert!(scene.delete_mesh("tuft", false).is_err());
    assert!(delete_asset(&mut scene, "blades", false).is_err());
    scene.delete_mesh("tuft", true).unwrap();
    delete_asset(&mut scene, "blades", true).unwrap();
    let grass = scene.world.grass_renderer(id).unwrap();
    assert_eq!((&grass.mesh, &grass.material), (&None, &None));
}

#[test]
fn a_scene_joined_beside_one_with_the_same_names_keeps_its_own_clumps() {
    let named = |tall: f32| {
        let (mut scene, id) = grown();
        let mut mesh = tuft();
        mesh.positions[2][1] = tall;
        scene.define_mesh("tuft", mesh).unwrap();
        let blades = MaterialAsset {
            roughness: tall / 10.0,
            ..Default::default()
        };
        scene.materials.insert("blades".into(), blades);
        let mut grass = scene.world.grass_renderer_mut(id).unwrap();
        (grass.mesh, grass.material) = (Some("tuft".into()), Some("blades".into()));
        drop(grass);
        scene
    };
    let path = crate::temp::dir().join(format!("grass_beside_{}.scene", std::process::id()));
    let path = path.to_string_lossy().into_owned();
    rusty::edit::save_to_file(&named(2.0), &path).unwrap();
    let mut scene = named(1.0);
    rusty::edit::scenes::load_additive(&mut scene, None, &path).unwrap();
    let _ = std::fs::remove_file(&path);
    let mut tall: Vec<(f32, f32)> = Vec::new();
    for id in scene.world.ids_with_grass_renderer() {
        let grass = scene.world.grass_renderer(id).unwrap();
        let mesh = &scene.meshes[grass.mesh.as_ref().unwrap()];
        let blades = &scene.materials[grass.material.as_ref().unwrap()];
        tall.push((mesh.data.positions[2][1], blades.roughness * 10.0));
    }
    tall.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert_eq!(tall, [(1.0, 1.0), (2.0, 2.0)]);
}

#[test]
fn a_persistent_grounds_clumps_keep_their_mesh_and_material_across_a_load() {
    let (mut scene, id) = grown();
    scene.define_mesh("tuft", tuft()).unwrap();
    let blades = MaterialAsset {
        roughness: 0.25,
        ..Default::default()
    };
    scene.materials.insert("blades".into(), blades.clone());
    let mut grass = scene.world.grass_renderer_mut(id).unwrap();
    (grass.mesh, grass.material) = (Some("tuft".into()), Some("blades".into()));
    drop(grass);
    scene.dont_destroy_on_load(id);
    let next = rusty::edit::to_scene_data(&Scene::new());
    let survivors = scene.load_survivors();
    let path = "rusty_3056_no_such_dir/level.scene";
    rusty::edit::load::swap_in(&mut scene, next, path, &survivors).unwrap();
    assert!(scene.meshes.contains_key("tuft"));
    assert_eq!(scene.materials.get("blades"), Some(&blades));
}
