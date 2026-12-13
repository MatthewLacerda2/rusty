//! Generate Lighting bakes no cube for a realtime probe and leaves its fields and its cube alone.

use super::super::lighting::{start_lighting, LightingBakeParams};
use super::super::reflection::reflection_dir;
use super::tests::probed;
use rusty_render::ibl::reflection_bake::cube_file;
use rusty_scene::{ProbeMode, ReflectionProbe, RefreshMode, Scene};

/// Probe `i` made realtime, holding a cube a bake left at index `at`.
fn realtime(scene: &mut Scene, path: &str, i: usize, at: usize) -> ReflectionProbe {
    let dir = reflection_dir(path);
    std::fs::create_dir_all(&dir).unwrap();
    let cube = cube_file(&dir, at);
    std::fs::write(&cube, b"its own cube").unwrap();
    let cube = cube.to_string_lossy().into_owned();
    scene.reflection_probes.edit(i, |p| {
        (p.mode, p.refresh_mode) = (ProbeMode::Realtime, RefreshMode::ViaScripting);
        p.cubemap_path = cube;
    });
    scene.reflection_probes.probes[i].clone()
}

/// False when no adapter ran the bake.
fn generate(scene: &mut Scene, path: &str) -> bool {
    let mut job = start_lighting(scene, Some(path), None, LightingBakeParams::default()).unwrap();
    if !job.report().ran_reflection_bake {
        return false;
    }
    while !job.step(scene, &mut |_| {}).unwrap() {}
    job.commit(scene).unwrap();
    true
}

#[test]
fn gpu_generate_lighting_leaves_a_realtime_probe_and_its_cube() {
    let (mut scene, path) = probed("realtime_kept", 0, 3);
    let was = realtime(&mut scene, &path, 1, 1);
    if !generate(&mut scene, &path) {
        return;
    }
    let probes = &scene.reflection_probes.probes;
    assert_eq!(probes[1], was, "its fields and cube path are as they were");
    let bytes = std::fs::read(&was.cubemap_path).unwrap();
    assert_eq!(bytes, b"its own cube", "no cube was baked over it");
    for i in [0, 2] {
        assert!(probes[i].irradiance.is_some(), "baked probe {i} was baked");
    }
}

#[test]
fn gpu_a_realtime_probe_placement_moved_drops_the_cube_its_old_index_owns() {
    let (mut scene, path) = probed("realtime_moved", 0, 3);
    scene.reflection_probes.edit(0, |p| p.manual = false);
    let was = realtime(&mut scene, &path, 1, 1);
    if !generate(&mut scene, &path) {
        return;
    }
    let probes = &scene.reflection_probes.probes;
    let moved = &probes[0];
    assert_eq!((moved.mode, moved.position), (was.mode, was.position));
    assert_eq!(moved.cubemap_path, "", "file 1 is probe 1's now");
    let file = std::fs::read(cube_file(&reflection_dir(&path), 1)).unwrap();
    assert_ne!(file, b"its own cube", "probe 1 was baked there");
}
