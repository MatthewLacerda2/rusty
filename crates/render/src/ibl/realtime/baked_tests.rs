//! A realtime probe beside a baked one: the bake leaves it, and only it follows the lamp.

use super::mode_tests::{frame, lamp_face, lamp_off, realtime_at, DARKER};
use super::room_tests::{lit_room, read_slot, RES};
use crate::Renderer;
use rusty_scene::{RefreshMode, Scene};

fn baked_mean(r: &Renderer, scene: &Scene) -> f32 {
    let path = &scene.reflection_probes.probes[0].cubemap_path;
    let slot = r.reflection_probes.slot(path, RES).expect("resident");
    lamp_face(&read_slot(r, slot, 0))
}

#[test]
fn gpu_a_realtime_probe_follows_the_lamp_where_a_baked_one_keeps_it() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let mut scene = lit_room();
    let realtime = realtime_at(&mut scene, RefreshMode::EveryFrame);
    let dir =
        rusty_test_support::temp::dir().join(format!("realtime_baked_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    r.bake_reflections(&mut scene, &dir).unwrap();
    let probes = &scene.reflection_probes.probes;
    assert!(probes[0].irradiance.is_some(), "the baked probe was baked");
    let skipped = &probes[realtime];
    assert!(skipped.cubemap_path.is_empty() && skipped.irradiance.is_none());
    frame(&mut r, &scene);
    let (baked, lit) = (baked_mean(&r, &scene), shown_at(&r, realtime));
    lamp_off(&mut scene);
    frame(&mut r, &scene);
    assert_eq!(
        baked_mean(&r, &scene),
        baked,
        "the baked cube keeps the lamp"
    );
    let dark = shown_at(&r, realtime);
    assert!(dark < lit * DARKER, "realtime: {dark} < {lit}");
}

#[test]
fn gpu_a_realtime_probe_is_never_normalised_by_the_baked_light() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let mut scene = lit_room();
    let i = realtime_at(&mut scene, RefreshMode::EveryFrame);
    let stored = rusty_scene::Sh9::default();
    scene.reflection_probes.set_irradiance(i, Some(stored));
    frame(&mut r, &scene);
    let probe = &scene.reflection_probes.probes[i];
    let placed = r.realtime_probes.placed(i, probe);
    assert_eq!(
        placed.irradiance, None,
        "placed without its stored irradiance"
    );
    let resident = r.reflection_probes.resident(&placed);
    assert!(
        resident.is_some(),
        "the probe-ball gizmo finds it as placed"
    );
    let normalised = rusty_scene::ReflectionProbe {
        irradiance: Some(stored),
        ..placed.into_owned()
    };
    let shaded = r.reflection_probes.resident(&normalised);
    assert_eq!(shaded, None, "its uniform scales by 1");
}

fn shown_at(r: &Renderer, index: usize) -> f32 {
    super::mode_tests::shown(r, index).expect("shown")
}
