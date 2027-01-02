//! What a shadow map draws of a mesh with generated levels.

use glam::Vec3;

use super::super::atlas::gpu_fixture::lamp;
use crate::ibl::cubemap_capture::CaptureLens;
use crate::lod::mesh_levels::fixture::{balls, eye, shot, view, FULL, SIDE};
use crate::test_gpu::headless_or_skip;
use crate::{RenderCounters, Renderer};
use rusty_scene::create::Primitive;
use rusty_scene::Scene;

/// The triangles of each shadow draw, lists of them once.
fn cast(r: &Renderer) -> Vec<u64> {
    let drawn = r.shadow_renderer.drawn.iter();
    let mut cast: Vec<u64> = drawn.map(|&(indices, _)| u64::from(indices / 3)).collect();
    cast.sort_unstable();
    cast.dedup();
    cast
}

/// What the camera drew of its one ball.
fn seen(c: &RenderCounters) -> u64 {
    FULL - c.mesh_lod_triangles_saved
}

#[test]
fn gpu_a_ball_casts_the_level_the_camera_draws() {
    let Some(mut r) = headless_or_skip(SIDE, SIDE) else {
        return;
    };
    let (mut scene, ids) = balls(&[Vec3::ZERO]);
    let mut view = view(&r);
    let out = (0..24).map(|i| 1.2 * 1.2f32.powi(i));
    // Back again, the slack holds a level past where it was taken.
    let walk: Vec<f32> = out.clone().chain(out.rev()).collect();
    let mut levels = Vec::new();
    for &z in &walk {
        let (_, c) = shot(&mut r, &mut view, (&scene, &eye(z)), 1.0);
        assert_eq!(cast(&r), [seen(&c)], "{z} m");
        let volumes = r.shadow_renderer.drawn.len() as u64;
        assert_eq!(c.shadow_triangles, volumes * seen(&c));
        levels.push(seen(&c));
    }
    levels.dedup();
    assert!(levels.len() > 6, "{levels:?}");
    shot(&mut r, &mut view, (&scene, &eye(60.0)), 0.0);
    assert_eq!(cast(&r), [FULL], "turned off");
    // Kept by the sun's layers, drawn here for the first time.
    scene.world.set_static(ids[0], true);
    let (_, c) = shot(&mut r, &mut view, (&scene, &eye(60.0)), 1.0);
    assert!(seen(&c) < FULL);
    assert_eq!(cast(&r), [seen(&c)]);
}

/// A static ball under a lamp, 20 m before the origin, and no sun.
fn lit() -> Scene {
    let (mut scene, ids) = balls(&[-Vec3::Z * 20.0]);
    scene.world.set_static(ids[0], true);
    let sun = scene.find_entity_by_name("Sun").unwrap();
    scene.world.set_active(sun, false);
    let (over, down) = (Vec3::new(0.0, 4.0, -20.0), Vec3::new(0.1, -1.0, 0.0));
    lamp(&mut scene, Primitive::SpotLight, over, down, true);
    scene
}

#[test]
fn gpu_a_lamps_kept_tile_stays_while_the_level_changes() {
    let Some(mut r) = headless_or_skip(SIDE, SIDE) else {
        return;
    };
    let scene = lit();
    let mut view = view(&r);
    for z in [-9.0, -9.0] {
        shot(&mut r, &mut view, (&scene, &eye(z)), 1.0);
    }
    let mut levels = Vec::new();
    for step in 0..22 {
        let z = step as f32 * 0.2 - 9.0;
        let (_, c) = shot(&mut r, &mut view, (&scene, &eye(z)), 1.0);
        let kept = (c.shadow_atlas_cached, c.shadow_atlas_rebaked);
        assert_eq!((kept, c.shadow_draws), ((1, 0), 0), "{z}");
        levels.push(seen(&c));
    }
    levels.dedup();
    assert!(levels.len() > 1, "the walk crosses a border: {levels:?}");
    let (_, c) = shot(&mut r, &mut view, (&scene, &eye(-4.8)), 0.0);
    assert_eq!(c.shadow_atlas_rebaked, 1, "levels off");
    assert_eq!(cast(&r), [FULL]);
}

#[test]
fn gpu_a_light_bake_reads_full_shadows_whatever_was_drawn_before() {
    let Some(mut r) = headless_or_skip(SIDE, SIDE) else {
        return;
    };
    let scene = lit();
    let bake = |r: &mut Renderer| {
        let lens = CaptureLens {
            shadows: true,
            ..Default::default()
        };
        let at = Vec3::new(0.0, 0.0, -17.0);
        r.capture_reflection_cubemap(&scene, at, 32, lens).0.faces
    };
    let fresh = bake(&mut r);
    let mut view = view(&r);
    r.shadow_renderer.invalidate_static_cache();
    let (_, c) = shot(&mut r, &mut view, (&scene, &eye(20.0)), 1.0);
    assert!(seen(&c) < FULL && cast(&r) == [seen(&c)]);
    assert!(r.shadow_renderer.atlas.coarse);
    assert!(bake(&mut r) == fresh);
    assert!(!r.shadow_renderer.atlas.coarse, "its tiles are drawn again");
}

/// A texture camera stands in the ball, and a screen shows it or not.
#[test]
fn gpu_a_monitors_camera_makes_the_shadow_as_fine_as_it_sees() {
    use rusty_components::{CameraComponent, MaterialComponent, RenderTarget, ShadowCasting};
    let Some(mut r) = headless_or_skip(SIDE, SIDE) else {
        return;
    };
    let (mut scene, _) = balls(&[Vec3::ZERO]);
    let pip = scene.add_entity("Pip".into());
    let target = Some(RenderTarget::new("pip", 64, 64));
    let camera = CameraComponent {
        target_texture: target,
        ..Default::default()
    };
    scene.world.set_camera(pip, Some(camera));
    let screen = rusty_scene::create::create_entity(&mut scene, "Screen", Some(Primitive::Plane));
    scene.world.mesh_mut(screen).unwrap().cast_shadows = ShadowCasting::Off;
    scene.materials.insert("screen".into(), Default::default());
    let worn = MaterialComponent::new("screen".to_string());
    scene.world.set_material(screen, Some(worn));
    for shown in [false, true] {
        let map = shown.then(|| "rt:pip".into());
        scene.materials.get_mut("screen").unwrap().base_color_map = map;
        let mut view = view(&r);
        let (_, c) = shot(&mut r, &mut view, (&scene, &eye(40.0)), 1.0);
        assert!(c.mesh_lod_triangles_saved > 0, "far off, it is coarse");
        assert_eq!(c.render_texture_draws, u32::from(shown));
        assert_eq!(cast(&r) == [FULL], shown, "{:?}", cast(&r));
    }
}
