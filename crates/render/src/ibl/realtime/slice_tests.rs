//! Each slicing mode through the frame: how many frames an update takes, and that the shown cube
//! changes only at its end.

use super::mode_tests::{frame, lamp_off, realtime, shown, DARKER};
use super::room_tests::RES;
use rusty_scene::{RefreshMode, TimeSlicing};

fn frames_to_show(slicing: TimeSlicing) -> Option<(usize, Vec<u32>)> {
    let mut r = crate::test_gpu::headless_or_skip(RES, RES)?;
    let mut scene = realtime(RefreshMode::ViaScripting);
    let ask = |scene: &rusty_scene::Scene| scene.reflection_probes.request_render(0).unwrap();
    ask(&scene);
    frame(&mut r, &scene);
    let lit = shown(&r, 0).expect("the first update, whole");
    lamp_off(&mut scene);
    scene
        .reflection_probes
        .edit(0, |p| p.time_slicing = slicing);
    let id = ask(&scene);
    let mut faces = Vec::new();
    for n in 1..30 {
        frame(&mut r, &scene);
        faces.push(r.frame_counters.realtime_probe_faces);
        let now = shown(&r, 0).expect("never blank");
        let pending = r.frame_counters.history_passes > 0;
        if scene.reflection_probes.renders.is_finished(id) {
            assert!(!pending, "nothing left to draw");
            assert!(now < lit * DARKER, "the new cube: {now} < {lit}");
            return Some((n, faces));
        }
        assert_eq!(now, lit, "{slicing:?} changed the shown cube at frame {n}");
        assert!(pending, "a settle draws on, frame {n}");
    }
    panic!("{slicing:?} never finished");
}

#[test]
fn gpu_no_time_slicing_updates_in_one_frame() {
    if let Some((frames, faces)) = frames_to_show(TimeSlicing::NoTimeSlicing) {
        assert_eq!((frames, faces), (1, vec![6]));
    }
}

#[test]
fn gpu_all_faces_at_once_takes_nine_frames() {
    if let Some((frames, faces)) = frames_to_show(TimeSlicing::AllFacesAtOnce) {
        assert_eq!(frames, 9);
        assert_eq!(faces, [6, 0, 0, 0, 0, 0, 0, 0, 0]);
    }
}

#[test]
fn gpu_individual_faces_take_fourteen_frames() {
    if let Some((frames, faces)) = frames_to_show(TimeSlicing::IndividualFaces) {
        assert_eq!(frames, 14);
        assert_eq!(faces[..7], [1, 1, 1, 1, 1, 1, 0]);
    }
}
