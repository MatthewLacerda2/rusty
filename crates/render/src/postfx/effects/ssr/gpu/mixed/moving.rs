//! *Mixed* over moving objects, on by default (`trace_dynamic_objects`): a moving cube is traced
//! where it is each frame, by its own top, and only while the switch is on.

use glam::Vec3;

use super::super::fixture::{place, H, MIRROR, W};
use super::{eye, mean, red_share, room, shot, statics_only, ABOVE};
use crate::{RenderView, Renderer, OFFSCREEN_FORMAT};
use rusty_scene::create::{primitive_mesh_component, Primitive};
use rusty_scene::Scene;

/// One frame: the floor's red share and (static top, moving top) rebuilds.
fn frame(r: &mut Renderer, view: &mut RenderView, scene: &Scene) -> (f32, (u32, u32)) {
    let out = view.color_target_view().unwrap();
    r.render(view, scene, &eye(), &out, false);
    let target = view.color_target().unwrap();
    let frame = crate::readback::read_texture_rgba8(&r.device, &r.queue, target, W, H);
    let c = r.frame_counters;
    (
        red_share(&frame),
        (c.ray_tree_rebuilds, c.ray_moving_rebuilds),
    )
}

#[test]
fn gpu_mixed_reflects_a_moving_cube_where_it_is_unless_trace_dynamic_objects_is_off() {
    let Some(mut r) = super::super::fixture::renderer() else {
        return;
    };
    let off = red_share(&shot(&mut r, &room(MIRROR, false, statics_only)));
    assert!(off < 0.02, "switched off, it is left out: {off}");
    let mut scene = room(MIRROR, false, |_| {});
    let mut view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, W, H);
    frame(&mut r, &mut view, &scene);
    let (on, _) = frame(&mut r, &mut view, &scene);
    assert!(on > 0.5, "a ray reflects the moving cube: {on}");
    let (statics, blends) = (r.ray_probe_builds(), r.ray_moving_probe_builds());
    let cube = scene.find_entity_by_name("Cube").unwrap();
    for (at, seen) in [(ABOVE - 30.0 * Vec3::Y, false), (ABOVE, true)] {
        place(&mut scene, cube, at, Vec3::new(4.0, 1.0, 4.0));
        let (share, rebuilds) = frame(&mut r, &mut view, &scene);
        assert_eq!(rebuilds, (0, 1), "a move rebuilds the moving top alone");
        assert_eq!(share > 0.5, seen, "traced where it went: {share}");
        assert!(seen || share < 0.02, "{share}");
    }
    assert_eq!(
        r.ray_probe_builds(),
        statics,
        "the statics' blends are kept"
    );
    assert_eq!(
        r.ray_moving_probe_builds(),
        blends + 2,
        "the mover's follow it"
    );
    scene.world.set_active(cube, false);
    let (hidden, _) = frame(&mut r, &mut view, &scene);
    assert!(hidden < 0.02, "hidden, it is not hit: {hidden}");
}

/// The surface cache, whose rays always hit it, puts it in the tree they share.
#[test]
fn gpu_mixed_leaves_a_moving_cube_out_while_the_surface_cache_traces_it() {
    let Some(mut r) = super::super::fixture::renderer() else {
        return;
    };
    let scene = room(MIRROR, false, |v| {
        statics_only(v);
        v.surface_cache.active = true;
        v.surface_cache.intensity = 0.0;
    });
    let share = red_share(&shot(&mut r, &scene));
    let held = &r.retained.scene(scene.id()).unwrap().rays;
    assert_eq!(held.moving_count(), 1, "the cache's rays hit it");
    assert!(share < 0.02, "its switch off, SSR leaves it out: {share}");
}

#[test]
fn gpu_mixed_shades_a_moving_hit_as_a_static_one() {
    let Some(mut r) = super::super::fixture::renderer() else {
        return;
    };
    let lit = |cube_static: bool| {
        let mut s = room(MIRROR, cube_static, |_| {});
        let cube = s.materials.get_mut("cube").unwrap();
        (cube.emissive, cube.base_color) = ([0.0; 3], [1.0; 3]);
        cube.base_color_map = Some(super::albedo::green_map().into());
        s
    };
    let still = mean(&shot(&mut r, &lit(true)));
    let moving = mean(&shot(&mut r, &lit(false)));
    eprintln!("[ssr] mixed moving hit: still {still:?}, moving {moving:?}");
    assert!(
        moving[1] > moving[0] + 20,
        "lit through its green map: {moving:?}"
    );
    let apart = (0..3).map(|c| (still[c] - moving[c]).abs()).max();
    assert!(apart <= Some(6), "{still:?} vs {moving:?}");
}

#[test]
fn gpu_mixed_a_moving_mirror_shows_no_speckle_of_itself() {
    let Some(mut r) = super::super::fixture::renderer() else {
        return;
    };
    let mut floor = |floor_static: bool| {
        let mut s = room(MIRROR, true, |_| {});
        let floor = s.find_entity_by_name("Floor").unwrap();
        s.world.set_static(floor, floor_static);
        shot(&mut r, &s)
    };
    let (still, moving) = (floor(true), floor(false));
    let off = still
        .chunks(4)
        .zip(moving.chunks(4))
        .filter(|(a, b)| (0..3).any(|c| i32::from(a[c]).abs_diff(i32::from(b[c])) > 16));
    let off = off.count() as f32 / (W * H) as f32;
    assert!(
        off < 0.01,
        "{off} of the frame differs from a static mirror"
    );
}

#[test]
fn gpu_mixed_takes_a_moving_balls_tree_from_the_warm_up_on_its_first_frame() {
    let Some(mut r) = super::super::fixture::renderer() else {
        return;
    };
    let mut scene = room(MIRROR, false, |_| {});
    // Not the floor's box, whose tree the static floor would bring.
    let cube = scene.find_entity_by_name("Cube").unwrap();
    let ball = primitive_mesh_component(Primitive::Sphere);
    scene.world.set_mesh(cube, ball);
    let sparse = r#"{"entities": [], "next_entity_id": 1, "selected_entity_id": null}"#;
    let mut data = rusty_scene::parse_scene_text(sparse, "warm.scene").unwrap();
    data.entities = scene.world.collect_entities();
    let mut warming = crate::warm::Warming::plan(&data);
    while r.warm_step(&data, &mut warming) {}
    let mut view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, W, H);
    let (seen, _) = frame(&mut r, &mut view, &scene);
    assert!(seen > 0.5, "traced on the first frame: {seen}");
    assert_eq!(r.frame_counters.ray_mesh_builds, 0, "built in the warm-up");
}
