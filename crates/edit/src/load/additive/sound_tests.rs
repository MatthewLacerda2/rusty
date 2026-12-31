use rusty_acoustics::SoundPaths;
use rusty_scene::sound_paths::path_of;
use rusty_scene::Scene;

/// Paths told apart by their cell.
fn paths(cell: f32) -> SoundPaths {
    let mut paths = SoundPaths::default();
    paths.from.cell = cell;
    paths
}

fn saved(name: &str, cell: f32) -> String {
    let dir = rusty_test_support::temp::dir().join("additive_sound");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name).to_string_lossy().into_owned();
    let mut scene = Scene::new();
    scene.add_entity(name.to_string());
    scene.put_baked_sound_paths(Some(paths(cell)));
    crate::save_to_file(&scene, &path).unwrap();
    path
}

fn cells(scene: &Scene) -> Vec<f32> {
    let sets = scene.sound_paths_sets().into_iter();
    sets.filter_map(|(_, p)| Some(p.as_ref()?.from.cell))
        .collect()
}

#[test]
fn each_loaded_scene_keeps_its_own_sound_paths_whichever_is_active_and_saves_them() {
    let (base, piece) = (saved("base.scene", 1.0), saved("piece.scene", 2.0));
    let mut scene = Scene::new();
    crate::load_from_file(&mut scene, &base).unwrap();
    crate::scenes::load_additive(&mut scene, Some(base.clone()), &piece).unwrap();
    assert_eq!(cells(&scene), [1.0, 2.0]);
    assert_eq!(scene.sound_paths.as_ref().unwrap().from.cell, 1.0);
    let handle = scene.loaded.handle_of(&piece).unwrap();
    scene.set_active_scene(handle);
    assert_eq!(scene.sound_paths.as_ref().unwrap().from.cell, 2.0);
    assert_eq!(cells(&scene), [1.0, 2.0]);
    let before = [&base, &piece].map(|p| std::fs::read(path_of(p)).unwrap());
    crate::scenes::save_all(&scene, None).unwrap();
    let after = [&base, &piece].map(|p| std::fs::read(path_of(p)).unwrap());
    assert_eq!(before, after, "neither takes the other's");
}
