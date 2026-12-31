//! A capture beside the player's shadow atlas: it takes none of the tiles the player's view holds.

use glam::Vec3;

use super::mode_tests::uncompressed;
use super::room_tests::RES;
use crate::readback::read_texture_rgba8;
use crate::{RenderView, Renderer, OFFSCREEN_FORMAT};
use rusty_core::settings::quality::LampAtlas;
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::{Camera, ProbeMode, RefreshMode, Scene, TimeSlicing};

/// Texels a side: 16 of the smallest tiles, two point lights.
pub(super) const ATLAS: u32 = 512;
const SIZE: u32 = 48;

pub(super) fn block(scene: &mut Scene, position: Vec3, scale: Vec3) -> u32 {
    let id = create_entity(scene, "Block", Some(Primitive::Box));
    let mut t = scene.world.transform_mut(id).unwrap();
    (t.position, t.scale) = (position, scale);
    drop(t);
    scene.world.set_static(id, true);
    id
}

pub(super) fn lamp(scene: &mut Scene, position: Vec3) -> u32 {
    let id = rusty_scene::create::create_live_light(scene, "Lamp", Primitive::PointLight);
    scene.world.transform_mut(id).unwrap().position = position;
    let mut light = scene.world.light(id).unwrap().clone();
    (light.range, light.intensity) = (4.0, 10.0);
    light.cast_shadows = true;
    scene.world.set_light(id, Some(light));
    id
}

/// Lamps along a hall, the player at its middle looking down -Z, a realtime probe behind.
pub(super) fn hall(lamps: usize) -> Scene {
    let mut scene = Scene::new();
    scene.skybox_path = String::new();
    scene.ambient_intensity = 0.0;
    block(&mut scene, Vec3::NEG_Y, Vec3::new(60.0, 0.4, 60.0));
    for i in 0..lamps {
        let z = 14.0 - 28.0 * i as f32 / (lamps - 1).max(1) as f32;
        lamp(&mut scene, Vec3::new(0.0, 2.0, z));
        block(&mut scene, Vec3::new(1.0, 0.0, z - 1.0), Vec3::ONE);
    }
    let i = (scene.reflection_probes).add(Vec3::new(0.0, 1.0, 9.0), Vec3::splat(2.0));
    scene.reflection_probes.edit(i, |p| {
        (p.mode, p.refresh_mode) = (ProbeMode::Realtime, RefreshMode::ViaScripting);
        (p.resolution, p.time_slicing) = (Some(RES), TimeSlicing::IndividualFaces);
    });
    scene
}

pub(super) fn draw(r: &mut Renderer, scene: &Scene, yaw: f32) -> Vec<u8> {
    let mut view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, SIZE, SIZE);
    let out = view.color_target_view().unwrap();
    let eye = Camera::new(Vec3::Y, yaw, -10.0);
    r.render(&mut view, scene, &eye, &out, false);
    read_texture_rgba8(
        &r.device,
        &r.queue,
        view.color_target().unwrap(),
        SIZE,
        SIZE,
    )
}

#[test]
fn gpu_a_capture_in_a_crowded_atlas_bakes_no_tile_of_the_players_again() {
    let Some(mut r) = uncompressed() else {
        return;
    };
    r.quality.shadows.lamp_atlas_resolution = LampAtlas::Side(ATLAS);
    let scene = hall(6);
    draw(&mut r, &scene, -90.0);
    let still = draw(&mut r, &scene, -90.0);
    let c = r.frame_counters;
    assert_eq!((c.shadow_atlas_tiles, c.shadow_atlas_rebaked), (12, 0));
    assert_ne!(c.shadow_lights_dropped, 0, "control: more than it holds");

    let id = scene.reflection_probes.request_render(0).unwrap();
    let mut faces = 0;
    for n in 0..20 {
        let image = draw(&mut r, &scene, -90.0);
        let c = r.frame_counters;
        faces += c.realtime_probe_faces;
        assert_eq!(c.shadow_atlas_rebaked, 0, "frame {n}, {faces} faces in");
        assert!(image == still, "frame {n} draws another image");
    }
    assert!(scene.reflection_probes.renders.is_finished(id));
    assert_eq!(faces, 6);
}

#[test]
fn gpu_two_probes_capturing_in_one_frame_bake_none_of_the_players_tiles() {
    let Some(mut r) = uncompressed() else {
        return;
    };
    r.quality.shadows.lamp_atlas_resolution = LampAtlas::Side(ATLAS);
    r.quality.realtime_reflection_probes.faces_per_frame = 14;
    let mut scene = hall(6);
    let mut other = scene.reflection_probes.probes[0].clone();
    other.id = Default::default();
    scene.reflection_probes.probes.push(other);
    for i in 0..2 {
        let slicing = TimeSlicing::NoTimeSlicing;
        (scene.reflection_probes).edit(i, |p| p.time_slicing = slicing);
    }
    draw(&mut r, &scene, -90.0);
    for i in 0..2 {
        scene.reflection_probes.request_render(i).unwrap();
    }
    draw(&mut r, &scene, -90.0);
    let c = r.frame_counters;
    assert_eq!((c.realtime_probe_faces, c.shadow_atlas_rebaked), (12, 0));
}
