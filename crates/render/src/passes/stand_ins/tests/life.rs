//! When a stand-in draws, and what holds it.

use super::*;
use crate::ibl::cubemap_capture::CubemapFace;
use glam::IVec3;

const PAIR: [Block; 2] = [block(AHEAD), block(Vec3::new(2.5, 0.0, -9.0))];

#[test]
fn gpu_a_piece_s_stand_in_draws_while_it_is_out_and_never_while_it_is_in() {
    let Some(mut r) = renderer() else { return };
    let mut town = Town::new(&PAIR);
    let (_, both) = shot(&mut r, &town.scene, &eye());
    assert_eq!(
        (both.stand_ins, both.draw_calls, both.triangles),
        (2, 2, 24)
    );
    let handle = town.join(0);
    assert_eq!(drawn(&mut r, &town.scene), 1);
    town.scene.unload_scene(handle).expect("unloaded");
    assert_eq!(drawn(&mut r, &town.scene), 2);
}

#[test]
fn gpu_a_world_holds_its_stand_ins_until_it_closes_and_reads_them_again_on_an_open() {
    let Some(mut r) = renderer() else { return };
    let bare = shot(&mut r, &dark(), &eye()).1;
    let mut town = Town::new(&PAIR);
    let open = shot(&mut r, &town.scene, &eye()).1;
    // Two boxes of 24 corners and 36 indices, each with one 4×4 block.
    assert_eq!(open.mesh_bytes - bare.mesh_bytes, 2 * (24 * 32 + 36 * 4));
    assert_eq!(open.texture_bytes - bare.texture_bytes, 2 * 16);
    let still = shot(&mut r, &town.scene, &eye()).1;
    assert_eq!(still.uploads.count, 0, "resident, not read again");
    Streaming::close(&mut town.scene).expect("closed");
    let closed = shot(&mut r, &town.scene, &eye()).1;
    assert_eq!(closed.stand_ins, 0);
    assert_eq!(closed.mesh_bytes, bare.mesh_bytes);
    assert_eq!(closed.texture_bytes, bare.texture_bytes);
    town.open();
    assert_eq!(drawn(&mut r, &town.scene), 2);
}

#[test]
fn gpu_an_origin_shift_moves_the_stand_ins_with_the_world() {
    let Some(mut r) = renderer() else { return };
    let glowing = Block {
        glow: Some(Vec3::ONE),
        ..block(AHEAD)
    };
    let mut town = Town::new(&[glowing]);
    let before = shot(&mut r, &town.scene, &eye()).0;
    let by = town.scene.shift_origin(IVec3::new(3, 0, -2));
    let moved = Camera::new(by, -90.0, 0.0);
    let (after, counters) = shot(&mut r, &town.scene, &moved);
    assert_eq!(counters.stand_ins, 1);
    assert!(centre(&before)[0] > 200);
    assert_eq!(before, after);
    assert_eq!(drawn(&mut r, &town.scene), 0, "the old place is empty");
}

#[test]
fn gpu_a_camera_draws_only_the_stand_ins_it_sees() {
    let Some(mut r) = renderer() else { return };
    let town = Town::new(&PAIR);
    let mut viewmodel = eye();
    viewmodel.culling_mask = 1 << 5;
    assert_eq!(shot(&mut r, &town.scene, &viewmodel).1.stand_ins, 0);
    let away = Camera::new(Vec3::ZERO, 90.0, 0.0);
    assert_eq!(shot(&mut r, &town.scene, &away).1.stand_ins, 0);
}

#[test]
fn gpu_a_preview_drawn_inside_the_frame_shows_and_drops_none() {
    let Some(mut r) = renderer() else { return };
    let town = Town::new(&PAIR);
    assert_eq!(drawn(&mut r, &town.scene), 2);
    let preview = dark();
    let inside = r.aside(|r| drawn(r, &preview));
    assert_eq!(inside, 0);
    let after = shot(&mut r, &town.scene, &eye()).1;
    assert_eq!((after.stand_ins, after.uploads.count), (2, 0));
}

#[test]
fn gpu_a_bake_s_capture_sees_no_stand_in() {
    let Some(mut r) = renderer() else { return };
    let glowing = Block {
        glow: Some(Vec3::ONE),
        ..block(AHEAD)
    };
    let town = Town::new(&[glowing]);
    assert!(centre(&shot(&mut r, &town.scene, &eye()).0)[0] > 200);
    let capture = r.capture_static_cubemap(&town.scene, Vec3::ZERO, 8);
    let ahead = &capture.faces[CubemapFace::NegZ as usize];
    assert!(ahead.iter().all(|c| c.max_element() < 0.01), "{ahead:?}");
}
