use glam::Vec3;
use rusty_scene::streaming::WorldManifest;

use super::split_scene;
use super::tests::city;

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
