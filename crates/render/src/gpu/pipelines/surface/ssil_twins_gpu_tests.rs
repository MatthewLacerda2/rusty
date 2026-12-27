use super::ahead_gpu_tests::{bake, renderer};
use super::ssil_twins::OpaqueDraw;
use crate::gpu::pipelines::{Facing, Targets};
use crate::test_gpu::ssil::{block, draw, eye, on, point, scene, view, LAMP};
use crate::Renderer;
use glam::Vec3;
use rusty_components::{GrassRendererComponent, LightMode, PostProcessingComponent};
use rusty_core::settings::quality::GpuOcclusionCulling;
use rusty_scene::Scene;
use std::sync::Arc;
use std::time::{Duration, Instant};

type Draw = (OpaqueDraw, Facing);

/// The wall and the grass draw with `shader`, and an unlit box where `unlit`.
fn room([taa, unlit]: [bool; 2], shader: &str) -> Scene {
    let (mut room, _) = scene(on(1.0), LAMP);
    let glow = block(
        &mut room,
        "glow",
        (Vec3::new(1.6, 0.6, -4.5), Vec3::splat(0.8)),
        [0.7; 3],
    );
    // A mesh that is a light draws unlit, so no prepass draws it.
    room.world
        .set_light(glow, Some(point(0.0, LightMode::Realtime)));
    room.materials.get_mut("wall").unwrap().shader = Some(shader.into());
    room.materials.get_mut("glow").unwrap().shader = unlit.then(|| shader.into());
    let grass = GrassRendererComponent {
        mesh: Some("Box".into()),
        material: Some("wall".into()),
        density: 1.0,
        size: 0.2,
        ..Default::default()
    };
    let named = |id: &u32| room.world.name(*id).is_some_and(|n| *n == *"floor");
    let floor = room.world.ids_with_mesh().into_iter().find(named).unwrap();
    room.world.set_grass_renderer(floor, Some(grass));
    for id in room.world.ids_with_camera() {
        room.world.camera_mut(id).unwrap().taa_active = taa;
    }
    room
}

fn volume(room: &mut Scene, set: impl Fn(&mut PostProcessingComponent)) {
    for id in room.world.ids_with_post_processing() {
        set(&mut room.world.post_processing_mut(id).unwrap());
    }
}

fn every() -> Vec<Draw> {
    let sets = Targets::ALL.map(|t| [false, true].map(|p| [false, true].map(|s| (s, (t, p)))));
    let sets = sets.into_iter().flatten().flatten();
    let all = sets.map(|(ssil, drawn)| OpaqueDraw { ssil, drawn });
    all.flat_map(|d| Facing::ALL.map(|f| (d, f))).collect()
}

/// The authored shader's opaque pipelines: those built, and whether every one queued is.
fn built(r: &mut Renderer, shader: &str) -> (Vec<Draw>, bool) {
    let id = r.surface_shaders.pipeline_id(&r.device, Some(shader));
    let v = r.surface_shaders.get(id).expect("baked");
    let all = every();
    let done = |(d, f): &Draw| v.opaque(*d).is_built(*f);
    let settled = all.iter().all(|at| done(at) || !v.asked.has(at.0, at.1));
    (all.into_iter().filter(done).collect(), settled)
}

/// `[ssao, taa, ssr, unlit]`; with SSAO off, SSIL alone primes the pass. Each has a shader of its
/// own, so none finds another's pipelines.
const CAMERAS: [[bool; 4]; 3] = [
    [true, true, false, false],
    [false, true, true, true],
    [false, false, false, false],
];

fn switch(tag: &str, ssil: bool) {
    let Some((mut r, dir)) = renderer(tag) else {
        return;
    };
    r.quality.gpu_occlusion_culling = GpuOcclusionCulling::Off;
    r.surface_shaders.warm();
    for (i, camera) in CAMERAS.into_iter().enumerate() {
        let [ssao, taa, ssr, unlit] = camera;
        let shader = format!("blue{i}");
        bake(&dir, &shader);
        let mut room = room([taa, unlit], &shader);
        volume(&mut room, |v| {
            (v.ssil.active, v.ssao.active, v.ssr.active) = (ssil, ssao, ssr);
        });
        let mut v = view(&r);
        draw(&mut r, &mut v, &room, &eye(0.0));
        let from = Instant::now();
        while !built(&mut r, &shader).1 {
            assert!(from.elapsed() < Duration::from_secs(120), "{camera:?}");
            std::thread::sleep(Duration::from_millis(5));
        }
        let before = built(&mut r, &shader).0;
        volume(&mut room, |v| v.ssil.active = !ssil);
        draw(&mut r, &mut v, &room, &eye(0.0));
        assert_eq!(built(&mut r, &shader).0, before, "{camera:?}");
    }
}

#[test]
fn gpu_ssil_turned_on_finds_every_authored_opaque_pipeline_built() {
    switch("twins_on", false);
}

#[test]
fn gpu_ssil_turned_off_finds_every_authored_opaque_pipeline_built() {
    switch("twins_off", true);
}

#[test]
fn gpu_a_renderer_never_warmed_builds_nothing_ahead() {
    let Some((mut r, dir)) = renderer("twins_lazy") else {
        return;
    };
    bake(&dir, "blue");
    let mut v = view(&r);
    draw(&mut r, &mut v, &room([false; 2], "blue"), &eye(0.0));
    assert!(r.surface_shaders.ssil_twins.idle());
}

#[test]
fn gpu_a_dropped_renderer_ends_its_twins_thread_with_the_queue_unbuilt() {
    let Some((mut r, dir)) = renderer("twins_dropped") else {
        return;
    };
    bake(&dir, "blue");
    let id = r.surface_shaders.pipeline_id(&r.device, Some("blue"));
    let pipelines = Arc::clone(r.surface_shaders.get(id).expect("baked"));
    let built = || {
        let done = |(d, f): &Draw| pipelines.opaque(*d).is_built(*f);
        every().iter().filter(|at| done(at)).count()
    };
    let before = built();
    for (twin, facing) in every() {
        (r.surface_shaders.ssil_twins).follow(&pipelines, twin, facing);
    }
    drop(r);
    // The thread and its queue held the others.
    assert_eq!(Arc::strong_count(&pipelines), 1, "the thread has ended");
    assert!(built() - before < every().len() - before, "not worked off");
}
