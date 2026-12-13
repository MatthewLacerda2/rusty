use std::path::Path;

use glam::Vec3;
use rusty_components::JointComponent;
use rusty_scene::streaming::WorldManifest;

use super::split_scene;
use super::tests::{city, loaded};

#[test]
fn a_piece_box_holds_its_entities_bounds_not_the_grid_cell() {
    let dir = rusty_test_support::temp::dir();
    split_scene(&city(&dir), Vec3::splat(10.0)).unwrap();
    let manifest = WorldManifest::load(&dir, "city.world.json").unwrap();
    let a = &manifest.pieces[1];
    assert_eq!(a.scene, "city_0_0_0.scene");
    // A unit box at (5, 0, 5).
    assert!(
        a.min.distance(Vec3::new(4.5, -0.5, 4.5)) < 1e-4,
        "{}",
        a.min
    );
    assert!(a.max.distance(Vec3::new(5.5, 0.5, 5.5)) < 1e-4, "{}", a.max);
}

#[test]
fn a_bad_cell_or_a_missing_scene_is_an_error() {
    let dir = rusty_test_support::temp::dir();
    let path = city(&dir);
    for cell in [
        Vec3::ZERO,
        Vec3::new(10.0, -1.0, 10.0),
        Vec3::splat(f32::NAN),
    ] {
        let refused = split_scene(&path, cell).unwrap_err();
        assert!(refused.contains("positive"), "{refused}");
    }
    let missing = dir.join("nowhere.scene").to_string_lossy().into_owned();
    assert!(split_scene(&missing, Vec3::ONE).is_err());
    assert!(
        !dir.join("city.world.json").exists(),
        "a refusal writes nothing"
    );
}

#[test]
fn the_navmesh_goes_to_the_base() {
    let dir = rusty_test_support::temp::dir();
    let path = city(&dir);
    let navmesh = rusty_scene::nav_settings::navmesh_path(&path);
    std::fs::write(&navmesh, b"baked").unwrap();
    split_scene(&path, Vec3::splat(10.0)).unwrap();
    let base = dir.join("city_base.scene").to_string_lossy().into_owned();
    let copied = rusty_scene::nav_settings::navmesh_path(&base);
    assert_eq!(std::fs::read(copied).unwrap(), b"baked");
    let piece = dir.join("city_0_0_0.scene").to_string_lossy().into_owned();
    assert!(!rusty_scene::nav_settings::navmesh_path(&piece).exists());
}

#[test]
fn a_piece_holds_only_the_library_entries_its_entities_use() {
    let dir = rusty_test_support::temp::dir();
    let path = city(&dir);
    let read = |file: &str| {
        let text = std::fs::read_to_string(dir.join(file)).unwrap();
        rusty_scene::parse_scene_text(&text, file).unwrap()
    };
    let mut source = read("city.scene");
    for name in ["Brick", "Unused"] {
        source
            .materials
            .insert(name.into(), rusty_components::MaterialAsset::default());
    }
    let a = source.entities.iter_mut().find(|e| e.name == "A").unwrap();
    a.material = Some(rusty_components::MaterialComponent::new("Brick"));
    std::fs::write(&path, serde_json::to_string(&source).unwrap()).unwrap();
    split_scene(&path, Vec3::splat(10.0)).unwrap();
    assert!(read("city_base.scene").materials.contains_key("Unused"));
    let piece = read("city_0_0_0.scene");
    assert!(!piece.materials.contains_key("Unused"));
    assert!(piece.materials.contains_key("Brick"));
    let used = piece
        .entities
        .iter()
        .flat_map(crate::scenes::material_users);
    assert!(used.into_iter().all(|m| piece.materials.contains_key(&m)));
}

#[test]
fn a_reference_to_an_object_held_only_as_a_pivot_is_dropped_and_reported() {
    let dir = rusty_test_support::temp::dir();
    let path = city(&dir);
    let mut source = loaded(Path::new(&path));
    let (b, d) = (
        source.find_entity_by_name("B"),
        source.find_entity_by_name("D"),
    );
    let joint = JointComponent {
        connected_body: b,
        ..JointComponent::default()
    };
    source.world.set_joint(d.unwrap(), Some(joint));
    crate::save_to_file(&source, &path).unwrap();
    let split = split_scene(&path, Vec3::splat(10.0)).unwrap();
    assert!(
        split
            .dropped
            .iter()
            .any(|w| w.contains("'D'") && w.contains("'B'")),
        "{:?}",
        split.dropped
    );
    let piece = loaded(&dir.join("city_2_0_0.scene"));
    let d = piece.find_entity_by_name("D").unwrap();
    assert_eq!(
        piece.world.joint(d).unwrap().connected_body,
        None,
        "not pointed at the pivot"
    );
}
