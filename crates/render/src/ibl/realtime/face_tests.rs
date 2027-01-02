use glam::Vec3;

use super::room_tests::{lit_room, read_slot, update, RES};
use crate::gpu::ops::submit_seq;
use crate::ibl::faces::CubemapFace;
use crate::ibl::reflection_prefilter::source::decode_face;
use crate::readback::read_mip_bytes;
use crate::Renderer;

/// The capture target's mip 0: what the faces rendered so far left in it.
fn captured(r: &Renderer) -> Vec<Vec<Vec3>> {
    let [cube, _] = r.realtime_probes.captured().expect("allocated");
    (0..6)
        .map(|face| {
            decode_face(&read_mip_bytes(
                &r.device,
                &r.queue,
                (cube, 0, face),
                (RES, RES),
                8,
            ))
        })
        .collect()
}

#[test]
fn gpu_a_one_face_capture_writes_only_that_face() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let mut scene = lit_room();
    let slot = update(&mut r, &scene);
    let before = captured(&r);
    let shown = read_slot(&r, slot, 0);
    for wall in ["PosX", "NegX", "PosY", "NegY", "PosZ", "NegZ"] {
        let m = scene.materials.get_mut(&format!("{wall}_mat")).unwrap();
        m.emissive = m.emissive.map(|c| c * 0.5);
    }
    assert!(r.render_realtime_faces(&scene, 0, &[CubemapFace::NegY]));
    let after = captured(&r);
    for face in CubemapFace::ALL {
        let (was, now) = (&before[face as usize], &after[face as usize]);
        match face {
            CubemapFace::NegY => assert_ne!(was, now, "the rendered face changed"),
            _ => assert_eq!(was, now, "{face:?} was not rendered"),
        }
    }
    assert!(
        !r.finish_realtime_probe(0),
        "five faces of this update are missing"
    );
    assert_eq!(read_slot(&r, slot, 0), shown, "the shown cube is untouched");
}

#[test]
fn gpu_a_face_goes_out_in_one_submit() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let scene = lit_room();
    // The first update also bakes the sky's reflection and fills the scene's tables.
    update(&mut r, &scene);
    let before = submit_seq();
    assert!(r.render_realtime_faces(&scene, 0, &[CubemapFace::NegY, CubemapFace::NegZ]));
    assert_eq!(submit_seq() - before, 2, "two faces");
}

#[test]
fn gpu_without_realtime_probes_nothing_is_allocated() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let mut scene = lit_room();
    r.update_reflection_probes(&scene, Vec3::ZERO);
    assert!(
        !r.render_realtime_faces(&scene, 0, &CubemapFace::ALL),
        "probe 0 is baked"
    );
    assert!(r.realtime_probes.captured().is_none() && r.realtime_probe_bytes() == 0);
    update(&mut r, &scene);
    assert!(
        r.realtime_probe_bytes() > 0,
        "a realtime probe's update allocates it"
    );
    scene.reflection_probes = Default::default();
    r.follow_realtime_probes(&scene);
    assert_eq!(
        r.realtime_probe_bytes(),
        0,
        "and the last one leaving frees it"
    );
}
