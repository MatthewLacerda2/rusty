//! The cross-fade: for half a second the stand-in and the piece's box share the pixels, with no
//! hole, whichever way the switch goes.

use super::*;
use rusty_components::{MaterialAsset, MaterialComponent};
use rusty_scene::create::{create_entity, Primitive};

/// A frame at game time `at`, over the middle of the face the eye sees: how much of it is the
/// blue box's rather than the red stand-in's (0 to 100, by mean colour, since the frame's
/// anti-aliasing blends the dither), with no hole in it.
pub(super) fn face(r: &mut Renderer, town: &mut Town, at: f32) -> (i32, u32) {
    town.scene.shader_time = at;
    let (px, counters) = shot(r, &town.scene, &eye());
    let (mut red, mut blue) = (0, 0);
    for y in RES / 2 - 4..RES / 2 + 4 {
        for x in RES / 2 - 4..RES / 2 + 4 {
            let p = &px[((y * RES + x) * 4) as usize..];
            assert!(
                p[0].max(p[2]) > 60,
                "a hole at {x},{y}, t {at}: {:?}",
                &p[..3]
            );
            (red, blue) = (red + i32::from(p[0]), blue + i32::from(p[2]));
        }
    }
    // Lavapipe: the stand-in is (128, 51, 58), the box blue by as much or more.
    let lead = (red - blue) / 64;
    let share = match lead {
        60.. => 0,
        ..=-60 => 100,
        _ => 50 - lead * 100 / 140,
    };
    (share, counters.stand_ins)
}

pub(super) fn town() -> Town {
    let mut scene = dark();
    scene.ambient_intensity = 1.0;
    let mut town = Town::spoilt(scene, &[block(AHEAD)], |_| {});
    let blue = MaterialAsset {
        base_color: [0.1, 0.1, 0.8],
        metallic: 0.0,
        roughness: 1.0,
        ..Default::default()
    };
    town.scene.materials.insert("blue".into(), blue);
    town
}

/// The piece's own box, in the stand-in's place.
pub(super) fn arrive(town: &mut Town) -> u32 {
    let scene = &mut town.scene;
    let id = create_entity(scene, "Box", Some(Primitive::Box));
    {
        let mut t = scene.world.transform_mut(id).expect("placed");
        (t.position, t.scale) = (AHEAD, Vec3::splat(2.0));
    }
    let paint = MaterialComponent::new("blue".to_string());
    scene.world.set_material(id, Some(paint));
    let path = town.path("0.scene");
    let settings = town.scene.settings();
    (town.scene).join_loaded(None, path, settings, &[id], Default::default())
}

pub(super) fn leave(town: &mut Town, handle: u32) {
    town.scene.unload_scene(handle).expect("unloaded");
    for id in town.scene.take_pending_destroys() {
        let doomed = town.scene.destroy_set(id);
        town.scene
            .despawn_batch(&doomed, rusty_scene::Despawn::TornDown);
    }
}

pub(super) fn mixed(share: i32) -> bool {
    (25..=75).contains(&share)
}

#[test]
fn gpu_the_two_share_the_pixels_as_a_piece_arrives_and_leaves() {
    let Some(mut r) = renderer() else { return };
    let mut town = town();
    assert_eq!(face(&mut r, &mut town, 1.0), (0, 1));
    let empty = r.retained.objects.live();

    let handle = arrive(&mut town);
    let (start, _) = face(&mut r, &mut town, 1.25);
    assert!(start < 15, "{start}");
    let (half, stand_ins) = face(&mut r, &mut town, 1.5);
    assert!(mixed(half) && stand_ins == 1, "arriving: {half}");
    assert_eq!(face(&mut r, &mut town, 1.8), (100, 0));

    leave(&mut town, handle);
    let (start, _) = face(&mut r, &mut town, 2.0);
    assert!(start > 85, "{start}");
    let (half, stand_ins) = face(&mut r, &mut town, 2.25);
    assert!(mixed(half) && stand_ins == 1, "leaving: {half}");
    assert!(r.retained.objects.live() > empty, "the box is held");
    assert_eq!(face(&mut r, &mut town, 2.6), (0, 1));
    assert_eq!(r.retained.objects.live(), empty, "and then let go");
}

#[test]
fn gpu_a_switch_no_frame_was_near_pops() {
    let Some(mut r) = renderer() else { return };
    let mut town = town();
    face(&mut r, &mut town, 1.0);
    let empty = r.retained.objects.live();
    let handle = arrive(&mut town);
    assert_eq!(face(&mut r, &mut town, 3.0), (100, 0));
    leave(&mut town, handle);
    assert_eq!(face(&mut r, &mut town, 5.0), (0, 1));
    assert_eq!(r.retained.objects.live(), empty);
}

#[test]
fn gpu_closing_the_world_lets_a_fading_piece_go() {
    let Some(mut r) = renderer() else { return };
    let mut town = town();
    face(&mut r, &mut town, 1.0);
    let empty = r.retained.objects.live();
    let handle = arrive(&mut town);
    face(&mut r, &mut town, 1.1);
    leave(&mut town, handle);
    face(&mut r, &mut town, 1.2);
    Streaming::close(&mut town.scene).expect("closed");
    town.scene.shader_time = 1.3;
    assert_eq!(drawn(&mut r, &town.scene), 0);
    assert_eq!(r.retained.objects.live(), empty);
}
