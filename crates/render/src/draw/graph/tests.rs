use super::order::{check, steps, Step};
use super::{Access, FrameResource, FrameResource::*};
use crate::draw::frame::{CAPTURE_PASSES, FRAME_PASSES};
use crate::EarlyFlushes;

const FLUSHES: [EarlyFlushes; 3] = [
    EarlyFlushes::None,
    EarlyFlushes::Occlusion,
    EarlyFlushes::OcclusionScene,
];

fn step(name: &'static str, [reads, writes, uploads]: [&'static [FrameResource]; 3]) -> Step {
    let access = Access {
        reads,
        writes,
        uploads,
    };
    Step {
        list: "TEST",
        name,
        access,
        sends: false,
    }
}

fn sent(mut step: Step) -> Step {
    step.sends = true;
    step
}

#[test]
fn every_stage_of_the_frame_reads_what_an_earlier_stage_wrote_and_no_upload_follows_its_reader() {
    // Today's order needs no early flush: it holds with each set, none included, and
    // with texture cameras or none.
    for flushes in FLUSHES {
        for textures in [false, true] {
            let frame = steps(("FRAME_PASSES", FRAME_PASSES), textures, flushes);
            let broken = check(&frame);
            let shape = format!("{flushes:?}, texture cameras {textures}");
            assert!(broken.is_empty(), "{shape}:\n{}", broken.join("\n"));
        }
    }
}

#[test]
fn a_capture_holds_too_reading_the_ray_tree_released() {
    for flushes in FLUSHES {
        let mut capture = steps(("CAPTURE_PASSES", CAPTURE_PASSES), false, flushes);
        // A capture never traces (no full post-FX chain): its stages read the tree as the
        // last frame's `finish` released it.
        capture.insert(0, step("released", [&[], &[RayTree], &[]]));
        let broken = check(&capture);
        assert!(broken.is_empty(), "{flushes:?}:\n{}", broken.join("\n"));
    }
}

#[test]
fn a_camera_stage_reading_what_a_frame_stage_writes_checks_against_that_stage() {
    let frame = steps(("FRAME_PASSES", FRAME_PASSES), false, EarlyFlushes::None);
    let at = |name: &str| frame.iter().position(|s| s.name == name).unwrap();
    // The shadow maps a camera's `scene` stage samples, the tables its `solids` uploads.
    assert!(at("shadows") < at("scene") && at("extract") < at("solids"));
    let without: Vec<Step> = frame.into_iter().filter(|s| s.name != "shadows").collect();
    let broken = check(&without);
    let scene = "`scene` of `CAMERA_PASSES` reads Shadows";
    assert!(broken.iter().any(|b| b.contains(scene)), "{broken:?}");
}

#[test]
fn a_read_before_its_writer_is_flagged_naming_the_stage_and_resource() {
    let lit = step("lit", [&[SceneColor], &[], &[]]);
    let forward = step("forward", [&[], &[SceneColor], &[]]);
    let broken = check(&[lit, forward]);
    assert_eq!(broken.len(), 1, "{broken:?}");
    assert!(
        broken[0].contains("`lit` of `TEST` reads SceneColor"),
        "{}",
        broken[0]
    );
    // Last frame's is read before any stage writes it.
    assert!(check(&[step("lit", [&[SsilSource], &[], &[]])]).is_empty());
    // So is what an earlier stage wrote or uploaded.
    assert!(check(&[forward, lit]).is_empty());
    let uploaded = step("upload", [&[], &[], &[SceneColor]]);
    assert!(check(&[uploaded, lit]).is_empty());
}

#[test]
fn an_upload_after_a_read_in_one_recording_is_flagged_and_a_send_between_passes() {
    let first = step("first", [&[], &[], &[CameraUniform]]);
    let draw = step("draw", [&[CameraUniform], &[], &[]]);
    let rewrite = step("rewrite", [&[], &[], &[CameraUniform]]);
    let broken = check(&[first, draw, rewrite]);
    assert_eq!(broken.len(), 1, "{broken:?}");
    let message = &broken[0];
    assert!(
        message.contains("`rewrite` uploads CameraUniform after `draw`"),
        "{message}"
    );
    assert!(message.contains("EARLY_FLUSHES"), "{message}");
    assert!(check(&[first, sent(draw), rewrite]).is_empty());
    // A send before the reader leaves the two in one recording still.
    assert_eq!(check(&[sent(first), draw, rewrite]).len(), 1);
    // An earlier write in the encoder's order is overtaken the same way.
    let copy = step("copy", [&[], &[CameraUniform], &[]]);
    assert_eq!(check(&[first, copy, rewrite]).len(), 1);
}

#[test]
fn texture_cameras_splice_only_when_asked_and_each_ends_a_recording() {
    let without = steps(("FRAME_PASSES", FRAME_PASSES), false, EarlyFlushes::None);
    let with = steps(("FRAME_PASSES", FRAME_PASSES), true, EarlyFlushes::None);
    // `post_fx` stands as the chain's steps.
    let chain = crate::postfx::effects::declared::chain().len();
    let cameras = crate::draw::camera::CAMERA_PASSES.len() - 1 + chain;
    assert_eq!(with.len(), without.len() + cameras);
    let last = with
        .iter()
        .rposition(|s| s.name == "render_textures")
        .unwrap()
        + cameras;
    assert!(with[last].sends && with[last].name == "handles");
}
