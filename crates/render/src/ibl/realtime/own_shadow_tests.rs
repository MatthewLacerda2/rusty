//! The lamps a capture shadows in room of its own.

use glam::Vec3;

use super::mode_tests::uncompressed;
use super::room_tests::{read_slot, RES};
use super::shadow_tests::{block, draw, hall, lamp, ATLAS};
use crate::CubemapFace;

#[test]
fn gpu_a_capture_whose_room_the_player_takes_draws_its_faces_again() {
    let Some(mut r) = uncompressed() else {
        return;
    };
    r.quality.shadows.lamp_atlas_resolution = ATLAS;
    // One lamp in the player's view, one behind that only the probe sees.
    let mut scene = hall(2);
    draw(&mut r, &scene, -90.0);
    let id = scene.reflection_probes.request_render(0).unwrap();
    let mut faces = 0;
    for n in 0..30 {
        if n == 3 {
            lamp(&mut scene, Vec3::new(1.0, 2.0, -12.0));
        }
        draw(&mut r, &scene, -90.0);
        faces += r.frame_counters.realtime_probe_faces;
        if n >= 3 {
            assert_eq!(r.frame_counters.shadowed_lights, 2, "the player's own");
        }
    }
    assert!(scene.reflection_probes.renders.is_finished(id));
    // Frame 3's face comes before the player's plan takes the room.
    assert_eq!(faces, 4 + 6);
}

/// How bright the floor is in the probe's cube of a hall of `lamps`, whose first stands by it, out
/// of the player's view.
fn reflected(lamps: usize, casts: bool) -> Option<f32> {
    let mut r = uncompressed()?;
    r.quality.shadows.lamp_atlas_resolution = ATLAS;
    r.quality.realtime_reflection_probes.faces_per_frame = 7;
    let mut scene = hall(lamps);
    let (first, _) = (scene.world.ids_with_light().into_iter())
        .map(|id| (id, scene.world.world_position(id).z))
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap();
    scene.world.transform_mut(first).unwrap().position = Vec3::new(0.0, 2.0, 9.0);
    scene.world.light_mut(first).unwrap().cast_shadows = casts;
    // A slab under it shades the floor the probe sees.
    block(
        &mut scene,
        Vec3::new(0.0, 1.6, 9.0),
        Vec3::new(1.0, 0.1, 1.0),
    );
    draw(&mut r, &scene, -90.0);
    scene.reflection_probes.request_render(0).unwrap();
    (0..20).for_each(|_| drop(draw(&mut r, &scene, -90.0)));
    let [key, _] = r.realtime_probes.keys(0);
    assert!(r.realtime_probes.ready(&key));
    let slot = r.reflection_probes.slot(&key, RES).expect("resident");
    let faces = read_slot(&r, slot, 0);
    let floor = &faces[CubemapFace::NegY as usize];
    Some(floor.iter().map(|t| t.element_sum()).sum())
}

#[test]
fn gpu_a_lamp_only_the_probe_sees_is_reflected_shadowed_while_there_is_room() {
    let [Some(room), Some(open), Some(full), Some(full_open)] =
        [(2, true), (2, false), (6, true), (6, false)].map(|(n, casts)| reflected(n, casts))
    else {
        return;
    };
    eprintln!("[probe's own lamp] room {room} of {open}, none {full} of {full_open}");
    assert!(room < 0.8 * open, "shadowed: {room} of {open}");
    assert_eq!(full, full_open, "no room: it lights unshadowed");
}
