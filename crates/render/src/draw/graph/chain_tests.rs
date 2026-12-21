use super::order::{chain_steps, check, steps, Step};
use super::FrameResource::*;
use crate::draw::frame::FRAME_PASSES;
use crate::postfx::effects::declared::access;
use crate::EarlyFlushes;

fn frame() -> Vec<Step> {
    steps(("FRAME_PASSES", FRAME_PASSES), false, EarlyFlushes::None)
}

fn at(steps: &[Step], name: &str) -> usize {
    (steps.iter().position(|s| s.name == name)).unwrap_or_else(|| panic!("no step `{name}`"))
}

#[test]
fn the_chain_stands_where_post_fx_runs_in_its_declared_order() {
    let frame = frame();
    assert!(!frame.iter().any(|s| s.name == "post_fx"));
    let (count, outline) = (at(&frame, "count"), at(&frame, "wireframe"));
    let chain: Vec<&str> = frame[count + 1..outline].iter().map(|s| s.name).collect();
    let names: Vec<&str> = chain_steps().map(|s| s.name).collect();
    assert_eq!(chain, names);
    // The scene passes by their orders, the composite, then the LDR passes, FXAA's last.
    let scene = [
        "depth_of_field",
        "taa",
        "motion_blur",
        "exposure",
        "bloom",
        "lens_flare",
    ];
    assert_eq!(chain[..scene.len()], scene);
    let ldr = ["composite", "custom_effects", "taa", "fxaa", "copy"];
    assert_eq!(chain[scene.len()..], ldr);
}

#[test]
fn a_pass_ordered_before_the_pass_that_writes_what_it_reads_is_flagged() {
    let mut frame = frame();
    let bloom = frame.remove(at(&frame, "bloom"));
    frame.insert(at(&frame, "depth_of_field"), bloom);
    let broken = check(&frame);
    let needle = "`bloom` of `POST_EFFECTS' scene passes` reads Effect(\"depth_of_field\")";
    assert!(broken.iter().any(|b| b.contains(needle)), "{broken:?}");
    // The lens flare, which reads bloom's targets, still runs after it.
    assert!(
        !broken.iter().any(|b| b.contains("`lens_flare`")),
        "{broken:?}"
    );
}

#[test]
fn post_fx_declares_the_chains_outside_reads_and_every_write() {
    let row = access();
    for read in [SceneColor, SceneDepth, Velocity, TaaReactive, Environment] {
        assert!(row.reads.contains(&read), "{read:?}: {:?}", row.reads);
    }
    // What a step of the chain wrote first is its own, as is every `last` read.
    let own = |r: &&super::FrameResource| matches!(r, Ldr | Effect(_));
    assert!(row.reads.iter().find(own).is_none(), "{:?}", row.reads);
    for write in [ChainOutput, TaaReactive, Ldr, Effect("taa")] {
        assert!(row.writes.contains(&write), "{write:?}: {:?}", row.writes);
    }
    assert!(row.uploads.is_empty());
}
