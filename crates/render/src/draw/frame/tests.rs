use super::passes::{Cameras, FrameStage};
use super::{CAPTURE_PASSES, FRAME_PASSES};

fn names(list: &[FrameStage]) -> Vec<&'static str> {
    list.iter().map(|stage| stage.name).collect()
}

#[test]
fn the_frame_runs_its_stages_in_todays_order() {
    assert_eq!(
        names(FRAME_PASSES),
        [
            "assets",
            "reflection_probes",
            "realtime_probes",
            "lightmaps",
            "fog_volume",
            "lighting",
            "extract",
            "sky_reflection",
            "decals",
            "camera_stack",
            "ray_tree",
            "particles",
            "shadows",
            "render_textures",
            "ui",
            "cameras",
            "screen",
            "finish",
        ]
    );
}

#[test]
fn a_capture_prepares_as_the_frame_does_then_draws_its_one_camera() {
    let mut frame = names(FRAME_PASSES);
    frame.retain(|n| *n != "camera_stack"); // a capture is given its camera
    let capture = names(CAPTURE_PASSES);
    let prepare = frame.iter().position(|n| *n == "ray_tree").unwrap();
    assert_eq!(capture[..prepare], frame[..prepare]);
    // A capture traces nothing, so it has no tree's stage before its particles'.
    assert_eq!(
        capture[prepare..],
        ["particles", "shadows", "cameras", "counters"]
    );
}

#[test]
fn stage_names_are_unique_and_each_list_runs_the_screen_cameras_once() {
    for list in [FRAME_PASSES, CAPTURE_PASSES] {
        let mut names = names(list);
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), list.len());
        let screens = list.iter().filter(|s| s.cameras == Cameras::Screen);
        assert_eq!(screens.count(), 1);
    }
}
