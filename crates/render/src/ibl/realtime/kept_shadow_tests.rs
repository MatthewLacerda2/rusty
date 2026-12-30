//! What a capture baked for itself serves the next one.

use glam::Vec3;

use super::mode_tests::uncompressed;
use super::room_tests::{read_slot, RES};
use super::shadow_tests::{block, draw, hall, lamp, ATLAS};
use crate::Renderer;
use rusty_core::settings::quality::LampAtlas;
use rusty_scene::{Scene, TimeSlicing};

/// Two probes behind the player, and between them three point lamps only they see: 18 tiles, whose
/// order of importance to one probe is the other's reversed.
fn two_probes() -> Option<(Renderer, Scene, [u32; 3])> {
    let mut r = uncompressed()?;
    r.quality.shadows.lamp_atlas_resolution = LampAtlas::Side(2 * ATLAS);
    r.quality.realtime_reflection_probes.faces_per_frame = 7;
    let mut scene = hall(0);
    for z in [9.0, 13.0] {
        block(&mut scene, Vec3::new(0.0, 1.2, z), Vec3::splat(0.6));
    }
    let mut other = scene.reflection_probes.probes[0].clone();
    other.id = Default::default();
    scene.reflection_probes.probes.push(other);
    for (i, z) in [(0, 8.0), (1, 14.0)] {
        scene.reflection_probes.edit(i, |p| {
            (p.position.z, p.time_slicing) = (z, TimeSlicing::NoTimeSlicing);
        });
    }
    let lamps = [9.0, 11.0, 13.0].map(|z| lamp(&mut scene, Vec3::new(0.0, 2.0, z)));
    draw(&mut r, &scene, -90.0);
    assert_eq!(r.frame_counters.shadow_atlas_tiles, 0, "control: unseen");
    Some((r, scene, lamps))
}

/// The shadow tiles a whole update of `probe` baked.
fn baked(r: &mut Renderer, scene: &Scene, probe: usize) -> u32 {
    let id = scene.reflection_probes.request_render(probe).unwrap();
    let (mut faces, mut tiles) = (0, 0);
    for _ in 0..8 {
        draw(r, scene, -90.0);
        faces += r.frame_counters.realtime_probe_faces;
        tiles += r.frame_counters.realtime_probe_tiles_baked;
    }
    assert!(scene.reflection_probes.renders.is_finished(id));
    assert_eq!(faces, 6);
    tiles
}

/// The tiles baked by five captures of the two probes in turns, and what the first then reflects.
fn turns(casts: bool, before: fn(&mut Renderer)) -> Option<([u32; 5], Vec<Vec<Vec3>>)> {
    let (mut r, mut scene, lamps) = two_probes()?;
    for lamp in lamps {
        scene.world.light_mut(lamp).unwrap().cast_shadows = casts;
    }
    let counts = [0, 0, 1, 1, 0].map(|probe| {
        before(&mut r);
        baked(&mut r, &scene, probe)
    });
    let [key, _] = r.realtime_probes.keys(0);
    let slot = r.reflection_probes.slot(&key, RES).expect("resident");
    Some((counts, read_slot(&r, slot, 0)))
}

#[test]
fn gpu_the_next_capture_of_either_probe_bakes_none_of_its_tiles_again() {
    let forget = |r: &mut Renderer| r.shadow_renderer.invalidate_static_cache();
    let (Some(kept), Some(again), Some(open)) = (
        turns(true, |_| ()),
        turns(true, forget),
        turns(false, |_| ()),
    ) else {
        return;
    };
    assert_eq!((kept.0, again.0), ([18, 0, 0, 0, 0], [18; 5]));
    assert!(kept.1 == again.1, "kept tiles reflect as new ones do");
    assert!(kept.1 != open.1, "control: the shadows show in it");
}

#[test]
fn gpu_a_lamp_whose_tiles_the_player_took_between_captures_is_baked_alone() {
    let Some((mut r, mut scene, lamps)) = two_probes() else {
        return;
    };
    assert_eq!(baked(&mut r, &scene, 0), 18);
    // The player's 48 of the 64 tiles reach into the farthest lamp's; the first's are free for it.
    scene.world.despawn(lamps[0]);
    for i in 0..8 {
        lamp(&mut scene, Vec3::new(0.0, 2.0, -6.0 - i as f32));
    }
    draw(&mut r, &scene, -90.0);
    assert_eq!(r.frame_counters.shadow_atlas_tiles, 48, "control");
    assert_eq!(baked(&mut r, &scene, 1), 6);
    assert_eq!(baked(&mut r, &scene, 0), 0);
}

#[test]
fn gpu_a_lamp_or_a_static_caster_moved_between_captures_is_baked_again() {
    let Some((mut r, mut scene, lamps)) = two_probes() else {
        return;
    };
    let at = Vec3::new(1.0, 0.0, 11.0);
    let caster = block(&mut scene, at, Vec3::ONE);
    assert_eq!(baked(&mut r, &scene, 0), 18);
    scene.world.transform_mut(lamps[1]).unwrap().position.x = 0.5;
    assert_eq!(baked(&mut r, &scene, 1), 6, "that lamp alone");
    scene.world.transform_mut(caster).unwrap().position.x = -1.0;
    // As the editor does on a static's move; every tile's bake goes.
    r.shadow_renderer.invalidate_static_cache();
    assert_eq!(baked(&mut r, &scene, 0), 18);
    assert_eq!(baked(&mut r, &scene, 1), 0);
}
