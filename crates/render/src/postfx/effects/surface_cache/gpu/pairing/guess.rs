//! Which pixels have a lightmap SSIL reads off last frame's picture: where another surface was
//! there, or none, neither a cached surface may take its light twice nor a lightmapped one lose it.

use super::*;
use rusty_components::mesh::ShadowCasting;

const BY_WALL: [f32; 2] = [-5.4, -4.8];

fn eye(pitch: f32) -> Camera {
    Camera::new(Vec3::new(0.0, 1.5, -2.0), -90.0, pitch)
}

const DOWN: f32 = -30.0;
/// Up the wall, the strip out of view.
const UP: f32 = 12.0;
/// Before the strip and none of the wall.
const OVER: Vec3 = Vec3::new(0.0, 1.0, -3.0);
const SCREEN: Vec3 = Vec3::new(0.16, 0.16, 0.02);
const AWAY: Vec3 = Vec3::new(0.0, -50.0, 0.0);

fn put(scene: &mut Scene, at: Vec3) {
    let id = scene.find_entity_by_name("screen").unwrap();
    scene.world.transform_mut(id).unwrap().position = at;
}

/// The red SSIL adds, a pixel, to a strip of floor by the wall once `last` has drawn the one frame
/// that counts.
fn added(r: &mut Renderer, scene: &mut Scene, last: Event) -> f32 {
    let [without, with] = [false, true].map(|on| {
        ssil_on(scene, on);
        let mut view = ssil::view(r);
        frames(r, &mut view, scene, &eye(DOWN), SETTLED);
        last(r, &mut view, scene);
        let lit = drawn(r, &view);
        let mut sum = 0.0;
        for i in 0..24 {
            let z = BY_WALL[0] + (BY_WALL[1] - BY_WALL[0]) * (i / 6) as f32 / 3.0;
            sum += at(
                &lit,
                &eye(DOWN),
                Vec3::new((i % 6) as f32 * 0.05 - 0.125, 0.0, z),
            )
            .x;
        }
        sum / 24.0
    });
    with - without
}

type Event = fn(&mut Renderer, &mut RenderView, &mut Scene);

/// The strip behind a screen for four frames, then in view again.
fn uncovered(r: &mut Renderer, view: &mut RenderView, scene: &mut Scene) {
    put(scene, OVER);
    frames(r, view, scene, &eye(DOWN), 4);
    put(scene, AWAY);
    frames(r, view, scene, &eye(DOWN), 1);
}

/// The camera turned from it for four frames, then back.
fn turned_to(r: &mut Renderer, view: &mut RenderView, scene: &mut Scene) {
    frames(r, view, scene, &eye(UP), 4);
    frames(r, view, scene, &eye(DOWN), 1);
}

#[test]
fn gpu_a_surface_just_come_into_view_is_neither_lit_twice_nor_without_ssil() {
    let Some(mut r) = renderer() else {
        return;
    };
    let scene_with = |paged: &str| {
        let mut scene = walled().0;
        let screen = ssil::block(&mut scene, "screen", (AWAY, SCREEN), [0.5; 3]);
        scene.world.mesh_mut(screen).unwrap().cast_shadows = ShadowCasting::Off;
        ssil::set_bounces(&mut scene, 1);
        page(&mut scene, &[paged]);
        scene
    };
    let [mut lightmapped, mut cached] = ["floor", "screen"].map(scene_with);
    for (name, last) in [("uncovered", uncovered as Event), ("turned to", turned_to)] {
        switch(&mut lightmapped, false);
        let whole = added(&mut r, &mut lightmapped, last);
        switch(&mut lightmapped, true);
        let [page, patch] = [&mut lightmapped, &mut cached].map(|scene| added(&mut r, scene, last));
        eprintln!("[surface cache] {name}, SSIL alone adds {whole}: beside the cache {page} to a lightmapped floor, {patch} to a cached one");
        assert!(whole > 0.01, "{name}: {whole}");
        assert!(
            (page / whole - 1.0).abs() < 0.05,
            "{name}: {page} of {whole}"
        );
        assert!(patch.abs() < 0.05 * whole, "{name}: {patch} of {whole}");
    }
}
