use glam::Vec3;

use super::{warning, FILE_BYTES, MANY};
use rusty_edit::authoring::{create_entity, Primitive};
use rusty_lighting::placement::test_level::block;
use rusty_scene::lighting::io::save_sh_sidecar;
use rusty_scene::Scene;

fn static_box(scene: &mut Scene, name: &str, size: Vec3) {
    let id = create_entity(scene, name, Some(Primitive::Box));
    scene.world.set_static(id, true);
    scene.world.transform_mut(id).unwrap().scale = size;
}

/// A Dust2's 100 m square, its boxes, and the plane under it.
fn level() -> Scene {
    let mut scene = Scene::new();
    block(
        &mut scene,
        Vec3::new(-50.0, -0.2, -50.0),
        Vec3::new(50.0, 0.0, 50.0),
    );
    static_box(&mut scene, "Crate", Vec3::new(2.0, 2.0, 2.0));
    static_box(&mut scene, "Wall", Vec3::new(40.0, 4.0, 0.3));
    static_box(&mut scene, "Far Ground", Vec3::new(9000.0, 0.1, 9000.0));
    static_box(&mut scene, "Roof", Vec3::new(20.0, 0.3, 20.0));
    scene
}

#[test]
fn a_bake_past_the_count_names_the_widest_meshes_and_the_ways_out() {
    let scene = level();
    assert_eq!(warning(&scene, MANY), None);
    let said = warning(&scene, 1_000_000).expect("a warning");
    for part in [
        "1000000 light probes",
        "850 MB",
        "'Far Ground' (id ",
        "9000 x 9000 m), 'Roof'",
        "'Wall'",
        "probeSpacing",
        "Scene.SetStatic",
    ] {
        assert!(said.contains(part), "{part}: {said}");
    }
    assert!(!said.contains("Crate"), "three are named: {said}");
}

#[test]
fn the_file_takes_about_what_the_warning_says() {
    let dir = rusty_test_support::temp::dir().join("rusty_probe_file_bytes");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("p.scene").to_string_lossy().into_owned();
    let mut scene = Scene::new();
    for i in 0..100 {
        scene.probes.add_probe(Vec3::X * i as f32);
    }
    for (i, probe) in scene.probes.probes_mut().iter_mut().enumerate() {
        for (k, c) in probe.sh.coeffs.iter_mut().enumerate() {
            let v = ((i * 9 + k) as f32 + 1.0).sqrt() * 0.0137;
            *c = [v, -v / 3.0, v / 7.0];
        }
    }
    save_sh_sidecar(&scene, &path).unwrap();
    let file = std::fs::read(rusty_scene::lighting::io::sidecar_path(&path)).unwrap();
    let each = file.len() / 100;
    assert!(each.abs_diff(FILE_BYTES) < FILE_BYTES / 10, "{each}");
    std::fs::remove_dir_all(&dir).ok();
}
