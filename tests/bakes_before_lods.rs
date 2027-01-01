//! A level baked before imports made levels of detail or ordered a mesh for the GPU: every bake
//! still matches it, with the levels and without (`fixtures/baked_before_lods/README.md`).

use std::path::Path;

use rusty::lighting::occlusion::fingerprint;
use rusty::navigation::NavigationGraph;
use rusty::scene::Scene;

const FIXTURE: &str = "tests/fixtures/baked_before_lods";

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().map(Result::unwrap) {
        let to = to.join(entry.file_name());
        match entry.path() {
            dir if dir.is_dir() => copy(&dir, &to),
            file => drop(std::fs::copy(file, to).unwrap()),
        }
    }
}

/// The level from a folder of its own, its model imported with `levels` or without.
fn level(levels: bool) -> (Scene, String) {
    let dir = crate::temp::file(&format!("baked_before_lods_{levels}"));
    copy(Path::new(FIXTURE), &dir);
    let at = dir.to_string_lossy().into_owned();
    let path = format!("{at}/level.scene");
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, text.replace(FIXTURE, &at)).unwrap();
    let model = dir.join("floor.obj");
    rusty::asset::sidecar::set_generate_mesh_lods(&model, levels).unwrap();
    let mut scene = Scene::new();
    rusty::edit::load_from_file(&mut scene, &path).unwrap();

    let ground = scene.find_entity_by_name("Ground").unwrap();
    let mesh = scene.world.mesh(ground).unwrap();
    let lods = mesh.lods().expect("an imported mesh");
    assert_eq!(lods.levels.is_empty(), !levels);
    assert_ne!(mesh.gpu_indices(), &mesh.indices[..], "the GPU's order");
    drop(mesh);
    (scene, path)
}

#[test]
fn lightmaps_and_probes_stay_in_date() {
    for levels in [true, false] {
        let (scene, _) = level(levels);
        assert!(!scene.lightmaps.inputs.is_empty(), "what the bake read");
        let changes = scene.lighting_out_of_date();
        assert!(changes.is_empty(), "{levels}: {}", changes.summary());
    }
}

#[test]
fn the_occlusion_bake_stays_in_date() {
    for levels in [true, false] {
        let (scene, _) = level(levels);
        let baked = scene.occlusion.as_deref().expect("read from its file");
        assert_eq!(baked.objects.len(), 6);
        for o in &baked.objects {
            assert_eq!(fingerprint(&scene, o.entity), Some(o.fingerprint));
        }
    }
}

#[test]
fn the_navmesh_stays_in_date() {
    for levels in [true, false] {
        let (scene, path) = level(levels);
        let bytes = std::fs::read(format!("{path}.navmesh")).unwrap();
        let rebaked = NavigationGraph::from_scene(&scene).restore(&scene, &bytes);
        assert_eq!(rebaked, Ok(0), "tiles baked again");
    }
}

#[test]
fn sound_paths_stay_in_date() {
    for levels in [true, false] {
        let (scene, _) = level(levels);
        assert!(scene.sound_paths.is_some(), "read from their file");
        assert_eq!(scene.sound_paths_out_of_date(), None);
    }
}
