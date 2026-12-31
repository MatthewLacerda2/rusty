//! The atlas grows or shrinks under a capture.

use super::*;
use CubemapFace::{PosX, PosY};

impl Rig {
    fn resize(&mut self, side: u32) {
        self.slots.refit(AtlasSize::of_side(side));
        self.quality.lamp_atlas_resolution = LampAtlas::Side(side);
    }
}

#[test]
fn a_size_that_changes_between_faces_starts_the_capture_over() {
    let mut rig = Rig::new();
    let lamps = [by_probe(1)];
    rig.face(&lamps, PosX);
    let quality = rig.quality;
    let tore = |rig: &mut Rig, side| {
        let held = held(&rig.slots, rig.scene, AtlasSize::of_side(side));
        rig.capture.tore(held, quality, |_| true)
    };
    assert!(!tore(&mut rig, 512), "control");
    assert!(tore(&mut rig, 1024) && !tore(&mut rig, 1024), "once");
}

#[test]
fn a_larger_atlas_leaves_a_probes_lamps_where_they_were_and_a_smaller_one_within_it() {
    let mut rig = Rig::new();
    let lamps = [by_player(1), by_probe(2)];
    let origins = |plan: AtlasPlan| plan.tiles.iter().map(|t| t.origin).collect::<Vec<_>>();
    let player = rig.player(&lamps, Vec3::ZERO);
    let small = origins(rig.face(&lamps, PosX));
    rig.resize(1024);
    rig.tore(&lamps);
    assert_eq!(rig.player(&lamps, Vec3::ZERO).tiles.len(), 6);
    rig.resize(512);
    rig.tore(&lamps);
    assert_eq!(origins(rig.face(&lamps, PosX)), small);
    assert_eq!(player.dropped, 0);

    let mut rig = Rig::new();
    rig.resize(1024);
    rig.capture.begin(rig.quality, rig.size());
    let far = origins(rig.face(&lamps, PosY));
    assert!(far.iter().flatten().any(|&o| o >= 512), "control: {far:?}");
    rig.resize(512);
    rig.tore(&lamps);
    let near = origins(rig.face(&lamps, PosY));
    assert_eq!(near.len(), far.len());
    assert!(near.iter().flatten().all(|&o| o < 512), "{near:?}");
}

#[test]
fn a_lamp_only_a_probe_shows_is_wanted_at_the_smallest_tile() {
    let mut rig = Rig::new();
    // The third finds no room.
    let lamps = [by_probe(1), by_probe(2), by_probe(3)];
    assert_eq!(rig.face(&lamps, PosX).dropped, 1, "control");
    let (ids, lights) = split(&lamps);
    let camera = Camera::new(Vec3::ZERO, -90.0, 0.0);
    let near = Frame {
        reach: Reach::of(5.0),
        ..rig.frame((&ids, &lights), &camera)
    };
    let cells = |frame: &Frame| Want::of(frame, None, &rig.capture).now;
    assert_eq!(cells(&near), 3 * 6);
    let left = Frame {
        ids: &[],
        lights: &[],
        ..near
    };
    assert_eq!(cells(&left), 0, "the lamps of another scene are none");
}
