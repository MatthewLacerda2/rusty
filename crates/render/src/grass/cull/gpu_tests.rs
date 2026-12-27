use glam::Vec3;
use rusty_core::settings::quality::GpuOcclusionCulling;

use crate::gpu::pipelines::plant_sway_tests::Sway;
use crate::grass::gpu_fixture::{meadow, red, walker};
use crate::motion::gpu_fixture::{view, H, W};
use crate::test_gpu::culling::culling_or_skip;
use crate::{readback, RenderCounters, RenderView, Renderer};
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::{Camera, Scene};

fn shot(
    r: &mut Renderer,
    view: &mut RenderView,
    scene: &Scene,
    cam: &Camera,
) -> (Vec<u8>, RenderCounters) {
    let out = view.color_target_view().unwrap();
    r.render(view, scene, cam, &out, false);
    let target = view.color_target().unwrap();
    let px = readback::read_texture_rgba8(&r.device, &r.queue, target, W, H);
    (px, r.frame_counters)
}

/// The last of a few frames, by when a count has been read back.
pub(super) fn settled(
    r: &mut Renderer,
    scene: &Scene,
    cam: &Camera,
) -> (Vec<u8>, RenderCounters, RenderView) {
    let mut view = view(r);
    for _ in 0..3 {
        shot(r, &mut view, scene, cam);
    }
    let (px, counters) = shot(r, &mut view, scene, cam);
    (px, counters, view)
}

fn wall(scene: &mut Scene) {
    let wall = create_entity(scene, "Wall", Some(Primitive::Box));
    let mut at = scene.world.transform_mut(wall).unwrap();
    (at.position, at.scale) = (Vec3::new(0.0, 2.0, -5.0), Vec3::new(60.0, 8.0, 0.2));
}

#[test]
fn gpu_the_cull_drops_clumps_and_moves_no_pixel() {
    let Some(mut r) = culling_or_skip(W, H) else {
        return;
    };
    let (mut scene, ground) = meadow(10.0);
    scene
        .world
        .grass_renderer_mut(ground)
        .unwrap()
        .draw_distance = 24.0;
    let level = Camera::new(Vec3::new(3.0, 0.4, 3.0), -40.0, 0.0);
    let down = Camera::new(Vec3::new(0.0, 3.0, 0.0), 20.0, -89.0);
    // Straight down, a sixteenth of what its cells hold is in view.
    let cams = [
        ("walking", walker(), 2),
        ("low", level, 2),
        ("down", down, 8),
    ];
    for (name, cam, part) in cams {
        r.grass_cull.off = true;
        let (whole, given, _) = settled(&mut r, &scene, &cam);
        r.grass_cull.off = false;
        let (px, kept, _) = settled(&mut r, &scene, &cam);
        assert!(red(&whole) > 100, "{name}: {}", red(&whole));
        assert!(whole == px, "{name}: a clump in view was dropped");
        let (kept, given) = (kept.grass_clumps, given.grass_clumps);
        assert!(kept > 0 && kept < given / part, "{name}: {kept} of {given}");
    }
}

#[test]
fn gpu_the_clumps_and_triangles_counted_are_those_the_gpu_drew() {
    let Some(mut r) = culling_or_skip(W, H) else {
        return;
    };
    let (mut scene, ground) = meadow(4.0);
    let (_, n, _) = settled(&mut r, &scene, &walker());
    scene.world.grass_renderer_mut(ground).unwrap().density = 0.0;
    let (_, bare, view) = settled(&mut r, &scene, &walker());
    assert_eq!(n.triangles - bare.triangles, u64::from(n.grass_clumps) * 12);
    assert_eq!(bare.grass_clumps, 0);
    assert!(view.grass.is_empty(), "no grass, no buffers");
}

#[test]
fn gpu_grass_behind_a_wall_is_dropped_where_the_occlusion_stage_ran() {
    let Some(mut r) = culling_or_skip(W, H) else {
        return;
    };
    let (mut scene, _) = meadow(10.0);
    wall(&mut scene);
    let (px, hidden, _) = settled(&mut r, &scene, &walker());
    r.quality.gpu_occlusion_culling = GpuOcclusionCulling::Off;
    let (without, all, _) = settled(&mut r, &scene, &walker());
    assert!(px == without, "what the wall hides changes no pixel");
    let (hidden, all) = (hidden.grass_clumps, all.grass_clumps);
    assert!(hidden > 0 && hidden < all / 2, "{hidden} of {all}");
}

#[test]
fn gpu_a_view_turned_about_draws_what_a_fresh_one_does() {
    let Some(mut r) = culling_or_skip(W, H) else {
        return;
    };
    let (scene, _) = meadow(10.0);
    let (first, ..) = settled(&mut r, &scene, &walker());
    let mut away = walker();
    away.yaw += 180.0;
    let mut both = view(&r);
    shot(&mut r, &mut both, &scene, &away);
    let (again, _) = shot(&mut r, &mut both, &scene, &walker());
    assert!(
        first == again,
        "a view turned about keeps nothing of the last"
    );
}

/// Sparse, so one missing shows.
#[test]
fn gpu_a_clump_that_sways_into_view_is_drawn() {
    let Some(mut r) = culling_or_skip(W, H) else {
        return;
    };
    let sway = Sway::bake("grass_cull");
    let (mut scene, ground) = meadow(1.0);
    let blade = scene.materials.get_mut("blade").unwrap();
    blade.shader = Some(sway.0.clone());
    let strength = "plant_sway.strength".to_owned();
    blade.shader_params.insert(strength, vec![5.0]);
    scene.world.grass_renderer_mut(ground).unwrap().size = 0.5;
    let down = Camera::new(Vec3::new(0.0, 4.0, 0.0), 20.0, -89.0);
    for time in [0.0, 0.9, 1.8, 2.7] {
        scene.shader_time = time;
        r.grass_cull.off = true;
        let (whole, given, _) = settled(&mut r, &scene, &down);
        r.grass_cull.off = false;
        let (px, kept, _) = settled(&mut r, &scene, &down);
        let (whole_red, red) = (red(&whole), red(&px));
        assert!(
            whole_red > 50 && whole == px,
            "{red} of {whole_red} at {time}"
        );
        assert!(kept.grass_clumps < given.grass_clumps / 4, "the rest go");
    }
}
