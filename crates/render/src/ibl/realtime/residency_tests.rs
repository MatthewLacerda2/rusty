use glam::Vec3;

use crate::ibl::reflection_probes::gpu_tests::cube_file;
use crate::Renderer;
use rusty_scene::Scene;

/// In texels: every cube's face, so a slot's bytes are one figure.
const FACE: u32 = 64;

/// A realtime probe at the origin, then `baked` probes 4 m apart along +X, each its own cube.
fn level(baked: usize, name: &str) -> Scene {
    let mut scene = Scene::new();
    let set = &mut scene.reflection_probes;
    let i = set.add(Vec3::ZERO, Vec3::ONE);
    set.edit(i, |p| p.resolution = Some(FACE));
    for k in 1..=baked {
        let i = set.add(Vec3::new(4.0 * k as f32, 0.0, 0.0), Vec3::ONE);
        set.set_cubemap(i, cube_file(&format!("{name}_{k}.ktx2"), FACE, k as u8));
    }
    // Uncompressed 64-texel cubes are 256 KiB with mips: 2 MiB holds eight, two of them spares.
    scene.lighting_settings.reflections.budget_mb = 2;
    scene
}

fn uncompressed() -> Option<Renderer> {
    let mut r = crate::test_gpu::headless_or_skip(4, 4)?;
    r.reflection_probes.force_uncompressed();
    Some(r)
}

#[test]
fn gpu_a_realtime_probe_holds_two_slots_of_the_budget() {
    let scene = level(10, "two_slots");
    {
        let Some(mut baked) = uncompressed() else {
            return;
        };
        baked.update_reflection_probes(&scene, Vec3::ZERO);
        assert_eq!(baked.reflection_probes.loads, 6, "baked, six cubes fit");
    }
    let Some(mut r) = uncompressed() else {
        return;
    };
    let id = scene.reflection_probes.probes[0].id.get();
    r.realtime_probes.set(&[(0, id)]);
    r.update_reflection_probes(&scene, Vec3::ZERO);
    assert_eq!(
        r.reflection_probes.loads, 4,
        "realtime, it takes two of the six"
    );
    for key in r.realtime_probes.keys(0) {
        assert!(
            r.reflection_probes.slot(&key, FACE).is_some(),
            "{key:?} holds a slot"
        );
    }
    let probes = &r.reflection_probes;
    assert_eq!(
        probes.probe_for(Vec3::ZERO),
        0,
        "no cube shows before its first update"
    );
    assert_ne!(probes.probe_for(Vec3::new(4.0, 0.0, 0.0)), 0);
    assert_eq!(
        probes.probe_for(Vec3::new(20.0, 0.0, 0.0)),
        0,
        "the fifth is past the budget"
    );
}

#[test]
fn gpu_a_realtime_probe_past_the_budget_is_left_out_as_a_baked_one_is() {
    let Some(mut r) = uncompressed() else {
        return;
    };
    let mut scene = level(1, "left_out");
    scene
        .reflection_probes
        .edit(1, |p| p.position = Vec3::new(0.1, 0.0, 0.0));
    scene.lighting_settings.reflections.budget_mb = 0;
    let id = scene.reflection_probes.probes[0].id.get();
    r.realtime_probes.set(&[(0, id)]);
    r.update_reflection_probes(&scene, Vec3::new(4.0, 0.0, 0.0));
    assert_eq!(
        r.reflection_probes.loads, 1,
        "the nearest, baked, is kept past a zero budget"
    );
    for key in r.realtime_probes.keys(0) {
        assert!(
            r.reflection_probes.slot(&key, FACE).is_none(),
            "{key:?} holds no slot"
        );
    }
    assert!(!r.finish_realtime_probe(0), "nothing to write into");
}
