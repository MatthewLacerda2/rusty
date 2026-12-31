use glam::Vec3;

use super::targets;
use crate::{RenderView, Renderer, OFFSCREEN_FORMAT};
use rusty_components::{CameraComponent, DofMode, SsrTracing};
use rusty_core::frame_stats::{MemoryPart, VideoMemory};
use rusty_core::settings::quality::LampAtlas;
use rusty_scene::create::{create_entity, default_post_processing, Primitive};
use rusty_scene::{Camera, Scene};

const RES: u32 = 64;

fn view(r: &Renderer) -> RenderView {
    RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, RES, RES)
}

fn draw(r: &mut Renderer, view: &mut RenderView, scene: &Scene) -> VideoMemory {
    let out = view.color_target_view().unwrap();
    let eye = Camera::new(Vec3::ZERO, -90.0, 0.0);
    r.render(view, scene, &eye, &out, false);
    r.video_memory().expect("a main frame was drawn")
}

fn part(memory: &VideoMemory, name: &str) -> MemoryPart {
    *(memory.parts.iter().find(|p| p.name == name)).expect("a row")
}

/// A floor under `n` shadowed point lamps, one behind the camera.
fn lamps(n: usize) -> Scene {
    let mut scene = Scene::new();
    scene.skybox_path = String::new();
    let floor = create_entity(&mut scene, "Floor", Some(Primitive::Plane));
    scene.world.transform_mut(floor).unwrap().position = Vec3::new(0.0, -1.0, -3.0);
    for i in 0..n {
        let id = create_entity(&mut scene, "Lamp", Some(Primitive::PointLight));
        let z = if i == 0 { 3.0 } else { -3.0 };
        scene.world.transform_mut(id).unwrap().position = Vec3::new(i as f32 * 0.2, 1.0, z);
        let mut light = scene.world.light(id).unwrap().clone();
        (light.range, light.cast_shadows) = (10.0, true);
        scene.world.set_light(id, Some(light));
    }
    scene
}

#[test]
fn gpu_an_atlas_too_small_wants_more_than_its_limit_and_one_with_room_what_it_holds() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let scene = lamps(3);
    let mut view = view(&r);
    r.ask_video_memory(true);
    r.quality.shadows.lamp_atlas_resolution = LampAtlas::Side(512);
    let small = part(&draw(&mut r, &mut view, &scene), "lamp_atlas");
    let side = |s: u64| s * s * 8;
    assert_eq!(small.held, side(512));
    assert_eq!(small.limit, Some(side(512)));
    // Six faces each at the largest tile, the lamp behind the camera too.
    assert_eq!(small.wanted, Some(3 * 6 * side(512)));
    r.quality.shadows.lamp_atlas_resolution = LampAtlas::Side(4096);
    let roomy = part(&draw(&mut r, &mut view, &scene), "lamp_atlas");
    assert_eq!(roomy.held, side(4096));
    assert_eq!(roomy.wanted, Some(roomy.held));
    r.quality.shadows.active = false;
    let off = part(&draw(&mut r, &mut view, &scene), "lamp_atlas");
    assert_eq!((off.held, off.limit, off.wanted), (0, Some(0), Some(0)));
}

#[test]
fn gpu_what_a_part_wants_is_worked_out_only_while_asked() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let (scene, mut view) = (lamps(1), view(&r));
    let idle = draw(&mut r, &mut view, &scene);
    assert!(idle.parts.iter().all(|p| p.wanted.is_none()), "{idle:?}");
    assert_eq!(r.shadow_renderer.atlas.wanted, 0);
    r.ask_video_memory(true);
    let asked = draw(&mut r, &mut view, &scene);
    assert!(asked.parts.iter().all(|p| p.wanted.is_some()), "{asked:?}");
}

/// Every effect with targets of its own, on a camera with TAA.
fn everything(scene: &mut Scene) {
    let camera = scene.add_entity("Camera".to_string());
    let lens = CameraComponent {
        taa_active: true,
        motion_blur_active: true,
        ..Default::default()
    };
    scene.world.set_camera(camera, Some(lens));
    let mut post = default_post_processing();
    (post.bloom.active, post.depth_of_field.mode) = (true, DofMode::Bokeh);
    (post.ssr.active, post.ssr.tracing) = (true, SsrTracing::Mixed);
    (post.ssao.active, post.volumetric_fog.active) = (true, true);
    post.surface_cache.active = true;
    scene.world.set_post_processing(camera, Some(post));
}

#[test]
fn gpu_each_row_is_what_the_allocator_holds_of_it_and_none_is_counted_twice() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let mut scene = lamps(2);
    everything(&mut scene);
    let mut view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, 512, 512);
    draw(&mut r, &mut view, &scene);
    r.ask_video_memory(true);
    let memory = draw(&mut r, &mut view, &scene);
    let (tree, c) = (part(&memory, "ray_structures").held, r.frame_counters);
    let in_hardware = c.ray_tree_hardware > 0;
    assert_eq!(
        tree > c.ray_tree_bytes,
        in_hardware,
        "{tree}, {}",
        c.ray_tree_bytes
    );
    let report = crate::gpu_memory(&r.device).expect("Vulkan reports");
    let sum = |names: &[&str]| names.iter().map(|n| part(&memory, n).held).sum::<u64>();
    let mut off = Vec::new();
    for (names, row) in [
        (&["targets"][..], "screen"),
        (&["lamp_atlas", "sun_maps"], "shadows"),
        (&["surface_cache"], "surface_cache"),
    ] {
        let counted = sum(names);
        let held = report.held.iter().find(|held| held.0 == row).unwrap().1;
        // Drivers round each texture up, and small buffers share a row's labels: of `screen`'s
        // 56.7 MB, 7 KB on lavapipe and 743 KB on an RTX 2060; of `shadows`, 220 KB on lavapipe.
        let slack = (512 << 10).max(held * 3 / 100);
        if counted == 0 || counted.abs_diff(held) > slack {
            off.push(format!("{row}: {counted} counted, {held} held"));
        }
    }
    assert!(off.is_empty(), "{off:?}");
    let parts: u64 = memory.parts.iter().map(|p| p.held).sum();
    assert!(parts <= report.allocated.unwrap(), "{parts} in the rows");
    if let Some(other) = memory.other() {
        let used = memory.card.unwrap().used.unwrap();
        assert_eq!(parts as i64 + other, used as i64);
    }
    drop(view);
    let left = targets::held();
    assert!(
        left < sum(&["targets"]) / 4,
        "{left} counted with the view gone"
    );
}
