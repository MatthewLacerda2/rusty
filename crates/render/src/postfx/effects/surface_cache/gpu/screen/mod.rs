//! What the opaque pass takes from the cache: a white room the sun enters through one window.

mod mapped;

use super::*;
use crate::test_gpu::ssil::{H, W};
use rusty_components::MaterialComponent;

pub(super) const WHITE: [f32; 3] = [0.8; 3];
pub(super) const RED: [f32; 3] = [0.8, 0.05, 0.05];
const AMBIENT: Vec3 = Vec3::new(0.03, 0.03, 0.03);

/// The room, 6 m wide, 3 m high and 6 m deep, its window high in the left wall. The sun comes
/// down through it onto the floor by the right wall.
pub(super) fn room(on: bool, ground: [f32; 3]) -> Scene {
    let mut scene = ssil::floor(Ssil::default());
    switch(&mut scene, on);
    scene.ambient_color = AMBIENT;
    let mut wall = |name, at: [f32; 3], size: [f32; 3], colour| {
        ssil::block(&mut scene, name, (at.into(), size.into()), colour);
    };
    wall("ground", [0.0, 0.0, -3.0], [6.0, 0.1, 6.4], ground);
    wall("ceiling", [0.0, 3.1, -3.0], [6.8, 0.2, 6.8], WHITE);
    wall("back", [0.0, 1.5, -6.2], [6.8, 3.4, 0.4], WHITE);
    wall("front", [0.0, 1.5, 0.4], [6.8, 3.4, 0.4], WHITE);
    wall("right", [3.2, 1.5, -3.0], [0.4, 3.4, 6.8], WHITE);
    wall("under", [-3.2, 0.7, -3.0], [0.4, 1.8, 6.8], WHITE);
    wall("over", [-3.2, 2.9, -3.0], [0.4, 0.6, 6.8], WHITE);
    wall("near", [-3.2, 2.0, -0.6], [0.4, 1.4, 2.4], WHITE);
    wall("far", [-3.2, 2.0, -5.4], [0.4, 1.4, 2.4], WHITE);
    let sun = sun(&mut scene, Vec3::new(1.0, -0.5, 0.0));
    scene.world.light_mut(sun).unwrap().intensity = 20.0;
    scene
}

/// The back wall, which faces along the sun's path.
const UNLIT: Vec3 = Vec3::new(0.5, 1.5, -6.0);

fn at(frame: &[u8], p: Vec3) -> Vec3 {
    Vec3::from(ssil::patch(frame, p)) / 15.0
}

#[test]
fn gpu_a_wall_no_light_reaches_is_lit_through_the_room_and_takes_the_floors_tint() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut lit = |on, ground| at(&ssil::settled(&mut r, &room(on, ground), SETTLED), UNLIT);
    let off = lit(false, WHITE);
    let [white, red] = [lit(true, WHITE), lit(true, RED)];
    eprintln!("[surface cache] the wall: off {off}, on {white}, over a red floor {red}");
    assert!(white.min_element() > 1.5 * off.max_element(), "lit");
    let tint = |c: Vec3| c.x / c.y.max(c.z);
    assert!((tint(white) - 1.0).abs() < 0.1, "white: {white}");
    assert!(tint(red) > 1.5, "the floor's red: {red}");
}

#[test]
fn gpu_the_intensity_scales_the_light_it_gives() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut lit = |intensity| {
        let mut scene = room(true, WHITE);
        for id in scene.world.ids_with_post_processing() {
            let mut volume = scene.world.post_processing_mut(id).unwrap();
            volume.surface_cache.intensity = intensity;
        }
        at(&ssil::settled(&mut r, &scene, SETTLED), UNLIT).x
    };
    let [none, one, two] = [0.0, 1.0, 2.0].map(&mut lit);
    eprintln!("[surface cache] intensity 0, 1, 2: {none} {one} {two}");
    // What is left at 0 is the environment's reflection.
    let [once, twice] = [one - none, two - none];
    assert!(once > 3.0 * none, "{none} of {one}");
    assert!((twice / once - 2.0).abs() < 0.05, "{two} of {one}");
}

#[test]
fn gpu_a_metal_takes_none_of_it() {
    let Some(mut r) = renderer() else {
        return;
    };
    let shot = |r: &mut Renderer, on| {
        let mut scene = room(on, WHITE);
        let mut back = scene.materials.get("back").unwrap().clone();
        back.metallic = 1.0;
        scene.materials.insert("metal".into(), back);
        let id = scene.find_entity_by_name("back").unwrap();
        let metal = MaterialComponent::new("metal".to_string());
        scene.world.set_material(id, Some(metal));
        at(&ssil::settled(r, &scene, 24), UNLIT)
    };
    let (off, on) = (shot(&mut r, false), shot(&mut r, true));
    assert_eq!(off, on, "its diffuse is black");
}

#[test]
fn gpu_the_first_frame_and_a_resize_fall_back_to_the_ambient_never_to_black() {
    let Some(mut r) = renderer() else {
        return;
    };
    let ambient = at(&ssil::settled(&mut r, &room(false, WHITE), 1), UNLIT).x;
    let scene = room(true, WHITE);
    let mut view = ssil::view(&r);
    let mut shot = |view: &mut RenderView| {
        let shot = ssil::draw(&mut r, view, &scene, &ssil::eye(0.0));
        at(&shot, UNLIT).x
    };
    let first = shot(&mut view);
    let settled = (0..SETTLED).map(|_| shot(&mut view)).last().unwrap();
    eprintln!("[surface cache] ambient {ambient}, first {first}, settled {settled}");
    assert!((first / ambient - 1.0).abs() < 0.02, "{first} of {ambient}");
    assert!(settled > 2.0 * first, "settles over frames");
    let device = r.device.clone();
    view.resize(&device, W / 2, H / 2);
    let out = view.color_target_view().unwrap();
    r.render(&mut view, &scene, &ssil::eye(0.0), &out, false);
    view.resize(&device, W, H);
    let shot = ssil::draw(&mut r, &mut view, &scene, &ssil::eye(0.0));
    let back = at(&shot, UNLIT).x;
    assert!((back / ambient - 1.0).abs() < 0.02, "resized: {back}");
}

/// The levels the 99th of a hundred values moves over a second.
pub(super) fn crawl(r: &mut Renderer, scene: &Scene, eye: &Camera) -> u8 {
    let mut view = ssil::view(r);
    frames(r, &mut view, scene, eye, 2 * SETTLED);
    let mut span = vec![(u8::MAX, 0); (W * H * 4) as usize];
    for _ in 0..10 {
        frames(r, &mut view, scene, eye, 5);
        let shot = ssil::draw(r, &mut view, scene, eye);
        for ((lo, hi), now) in span.iter_mut().zip(shot) {
            (*lo, *hi) = (now.min(*lo), now.max(*hi));
        }
    }
    let mut span: Vec<u8> = span.iter().map(|(lo, hi)| hi - lo).collect();
    span.sort_unstable();
    let [most, all] = [span[span.len() * 99 / 100], span[span.len() - 1]];
    eprintln!("[surface cache] still: 99% of values move {most} levels at most, all {all}");
    most
}

#[test]
fn gpu_the_light_of_a_still_room_does_not_crawl() {
    let Some(mut r) = renderer() else {
        return;
    };
    let most = crawl(&mut r, &room(true, RED), &ssil::eye(0.0));
    assert!(most <= 6, "{most} levels");
}

#[cfg(feature = "dev")]
#[test]
fn gpu_the_indirect_source_view_names_it() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut scene = room(true, WHITE);
    let cam = scene.find_entity_by_name("Camera");
    let mode = rusty_scene::view_mode::ViewMode::parse("IndirectSource").unwrap();
    scene.cameras.view_modes.set(cam, mode);
    let mut tint = |on| {
        switch(&mut scene, on);
        at(&ssil::settled(&mut r, &scene, 32), UNLIT)
    };
    let (ambient, cached) = (tint(false), tint(true));
    assert!(ambient.y < 0.5 * ambient.x, "orange: {ambient}");
    assert!(
        cached.y > 0.7 * cached.x && cached.z < 0.2 * cached.x,
        "yellow: {cached}"
    );
}

/// Every surface of the room lies along an axis: a normal 18° off one is a corner's or an edge's.
#[test]
fn gpu_a_crease_places_no_patch() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut view = ssil::view(&r);
    frames(&mut r, &mut view, &room(true, WHITE), &ssil::eye(0.0), 64);
    let all = patches(&r, &view);
    let square = |p: &&Patch| Vec3::from(p.normal).abs().max_element() > 0.95;
    let bent = all.len() - all.iter().filter(square).count();
    assert!(all.len() > 100, "{} patches", all.len());
    assert_eq!(bent, 0, "of {}", all.len());
}
