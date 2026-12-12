use super::order::check;
use super::{Access, FrameResource::*};
use crate::draw::camera::flushes_after;
use crate::draw::camera::passes::{CAMERA_PASSES, FRAME_INPUTS};
use crate::EarlyFlushes;

const fn access(
    reads: &'static [super::FrameResource],
    writes: &'static [super::FrameResource],
    uploads: &'static [super::FrameResource],
) -> Access {
    Access {
        reads,
        writes,
        uploads,
    }
}

fn never(_: &str) -> bool {
    false
}

#[test]
fn every_stage_reads_what_an_earlier_stage_wrote_and_no_upload_follows_its_reader_unflushed() {
    let stages: Vec<(&str, Access)> = CAMERA_PASSES.iter().map(|s| (s.name, s.access)).collect();
    // Today's order needs no early flush: it holds with each set, none included.
    for flushes in [
        EarlyFlushes::None,
        EarlyFlushes::Occlusion,
        EarlyFlushes::OcclusionScene,
    ] {
        let broken = check(&stages, FRAME_INPUTS, |name| flushes_after(flushes, name));
        assert!(broken.is_empty(), "{flushes:?}:\n{}", broken.join("\n"));
    }
}

#[test]
fn a_read_before_its_writer_is_flagged_naming_the_stage_and_resource() {
    let stages = [
        ("lit", access(&[SceneColor], &[], &[])),
        ("forward", access(&[], &[SceneColor], &[])),
    ];
    let broken = check(&stages, &[], never);
    assert_eq!(broken.len(), 1, "{broken:?}");
    assert!(
        broken[0].contains("`lit` reads SceneColor"),
        "{}",
        broken[0]
    );
    // A frame input is read before any stage writes it.
    assert!(check(&stages, &[SceneColor], never).is_empty());
    // So is what an earlier stage wrote or uploaded.
    let after = [stages[1], stages[0]];
    assert!(check(&after, &[], never).is_empty());
    let uploaded = [("upload", access(&[], &[], &[SceneColor])), stages[0]];
    assert!(check(&uploaded, &[], never).is_empty());
}

#[test]
fn an_upload_after_a_read_in_one_recording_is_flagged_and_a_flush_between_passes() {
    let stages = [
        ("first", access(&[], &[], &[CameraUniform])),
        ("draw", access(&[CameraUniform], &[], &[])),
        ("rewrite", access(&[], &[], &[CameraUniform])),
    ];
    let broken = check(&stages, &[], never);
    assert_eq!(broken.len(), 1, "{broken:?}");
    let message = &broken[0];
    assert!(
        message.contains("`rewrite` uploads CameraUniform after `draw`"),
        "{message}"
    );
    assert!(message.contains("EARLY_FLUSHES"), "{message}");
    assert!(check(&stages, &[], |name| name == "draw").is_empty());
    // A flush before the reader leaves the two in one recording still.
    assert_eq!(check(&stages, &[], |name| name == "first").len(), 1);
    // An earlier write in the encoder's order is overtaken the same way.
    let written = [
        stages[0],
        ("copy", access(&[], &[CameraUniform], &[])),
        stages[2],
    ];
    assert_eq!(check(&written, &[], never).len(), 1);
}
