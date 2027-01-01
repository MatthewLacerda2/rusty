use glam::Vec3;

use crate::fixture::{cube_file, probes_at, Stage};

#[test]
fn gpu_a_cube_that_fails_to_load_is_left_out_until_rewritten() {
    let Some(mut stage) = Stage::compressed() else {
        return;
    };
    let (broken, fine) = (
        cube_file("broken_8.ktx2", 8, 5),
        cube_file("fine_4.ktx2", 4, 5),
    );
    let scene = probes_at(&[(-2.0, &broken), (2.0, &fine)]);
    assert!(stage.reflection_probes.shape(&broken).is_some());
    let bytes = std::fs::read(&broken).unwrap();
    std::fs::write(&broken, &bytes[..bytes.len() - 1]).unwrap();
    rusty_test_support::logs::init();
    rusty_test_support::logs::take(); // what earlier code on this thread logged
    let frame = |stage: &mut Stage| {
        stage.update_reflection_probes(&scene, Vec3::ZERO);
        let logged = rusty_test_support::logs::take();
        logged
            .iter()
            .filter(|m| m.contains(broken.as_str()))
            .count()
    };
    assert_eq!(frame(&mut stage), 1, "the failed load warns once");
    let probes = &stage.reflection_probes;
    assert_eq!(probes.probe_for(Vec3::new(-2.0, 0.0, 0.0)), 0, "left out");
    assert_ne!(probes.probe_for(Vec3::new(2.0, 0.0, 0.0)), 0, "kept");
    assert_eq!(
        probes.face(),
        4,
        "the array is not sized for the refused cube"
    );
    let loads = probes.loads;
    assert_eq!(frame(&mut stage), 0, "the next frame does not warn");
    assert_eq!(stage.reflection_probes.loads, loads, "nor read it again");
    std::fs::write(&broken, &bytes).unwrap();
    stage.reflection_probes.forget(|path| path == broken);
    assert_eq!(frame(&mut stage), 0);
    let probes = &stage.reflection_probes;
    assert_ne!(probes.probe_for(Vec3::new(-2.0, 0.0, 0.0)), 0, "re-written");
}

#[test]
fn gpu_refusing_every_cube_gives_the_array_back() {
    let Some(mut stage) = Stage::compressed() else {
        return;
    };
    let broken = cube_file("only_broken_8.ktx2", 8, 5);
    let scene = probes_at(&[(0.0, &broken)]);
    assert!(stage.reflection_probes.shape(&broken).is_some());
    let bytes = std::fs::read(&broken).unwrap();
    std::fs::write(&broken, &bytes[..bytes.len() - 1]).unwrap();
    stage.rebuilt = false;
    stage.update_reflection_probes(&scene, Vec3::ZERO);
    assert_eq!(stage.reflection_probes.face(), 1, "the stand-in again");
    assert!(stage.rebuilt, "group 0 rebinds the stand-in");
}
