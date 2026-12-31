use std::time::Instant;

use glam::{Mat4, Vec3};

use super::super::persist_tests::light;
use super::super::plan::{faces, MAX_TILE, MIN_TILE};
use super::super::view::{Frame, Reach};
use super::super::{CaptureTiles, ShadowSlots};
use super::{Ask, AtlasFit, AtlasSize, Change, LampAtlas, Want};
use crate::clusters::LocalLight;
use rusty_scene::{LightType, Scene};

const MB: u64 = 1 << 20;

/// `n` megabytes of tiles.
pub(super) fn wants(mb: u64) -> Want {
    let cells = (mb * MB).div_ceil(super::cell_bytes(1));
    Want {
        now: cells,
        kept: cells,
    }
}

pub(super) fn mb(size: AtlasSize) -> u64 {
    size.bytes() / MB
}

fn first(wish: LampAtlas, want: Want, spare: Option<u64>) -> u64 {
    let mut fit = AtlasFit::default();
    let ask = Ask {
        wish,
        want: Some(want),
        spare,
        unmade: false,
    };
    fit.decide(Instant::now(), &ask, AtlasSize::LEAST);
    mb(fit.size())
}

#[test]
fn a_level_gets_the_least_that_holds_its_lamps_of_what_each_card_can_spare() {
    // `(free, for 8 MB, 133 MB and 600 MB of tiles)`: cards of 1, 2, 6 and 12 GB with the rest of
    // a game on them, then one with nothing left.
    let cards = [
        (700, [8, 128, 128]),
        (1500, [8, 256, 256]),
        (3600, [8, 256, 512]),
        (10_000, [8, 256, 512]),
        (0, [2, 2, 2]),
    ];
    for (free, sizes) in cards {
        let spare = Some(free * MB / 4);
        let got = [8, 133, 600].map(|want| first(LampAtlas::Auto, wants(want), spare));
        assert_eq!(got, sizes, "{free} MB free");
    }
}

#[test]
fn a_number_is_kept_whatever_the_lamps_want_but_for_what_the_card_can_spare() {
    let by_hand = LampAtlas::Side(4096);
    for want in [1, 600] {
        assert_eq!(first(by_hand, wants(want), Some(900 * MB)), 128);
        assert_eq!(first(by_hand, wants(want), Some(100 * MB)), 64);
        assert_eq!(
            first(by_hand, wants(want), None),
            128,
            "a card that is mute"
        );
    }
}

#[test]
fn with_no_word_of_the_card_auto_is_32_mb_whatever_the_lamps_want() {
    for want in [0, 8, 133, 600] {
        assert_eq!(first(LampAtlas::Auto, wants(want), None), 32);
    }
}

#[test]
fn every_size_doubles_the_last_a_square_then_two_side_by_side() {
    let mut size = AtlasSize::LEAST;
    assert_eq!(size.extent(), [512, 512]);
    while size < AtlasSize::MOST {
        let next = AtlasSize::holding(u64::from(size.cells()) + 1);
        let [w, h] = next.extent();
        assert_eq!(next.bytes(), 2 * size.bytes());
        assert!(w == h || w == 2 * h, "{w} x {h}");
        assert_eq!(u64::from(w * h) * 8, next.bytes());
        size = next;
    }
    assert_eq!(size.extent(), [8192, 8192]);
    assert_eq!(AtlasSize::of_side(2048), AtlasSize::UNSAID);
}

#[test]
fn a_frame_not_the_players_moves_no_size_the_lamps_decide() {
    let mut fit = AtlasFit::default();
    let ask = |want, wish| Ask {
        wish,
        want,
        spare: Some(900 * MB),
        unmade: false,
    };
    let mut decide = |want, wish| {
        let change = fit.decide(Instant::now(), &ask(want, wish), AtlasSize::LEAST);
        (change, mb(fit.size()))
    };
    let of_mb = |mb: u64| AtlasSize::within(mb * MB);
    assert_eq!(decide(None, LampAtlas::Auto), (None, 32));
    let settled = Some(Change::Anew(of_mb(8)));
    assert_eq!(decide(Some(wants(8)), LampAtlas::Auto), (settled, 8));
}

/// Of `lights`, under their indices, from the origin.
fn want(lights: &[LocalLight], slots: &mut ShadowSlots, probe: &CaptureTiles) -> Want {
    let lights: Vec<_> = lights.iter().map(|&light| (light, true)).collect();
    let ids: Vec<u32> = (0..lights.len() as u32).collect();
    let frame = Frame {
        lights: &lights,
        ids: &ids,
        view_proj: Mat4::IDENTITY,
        eye: Vec3::ZERO,
        size: AtlasSize::UNSAID,
        reach: Reach::of(50.0),
    };
    Want::of(&frame, Some(slots), probe)
}

#[test]
fn a_lamp_gone_dark_is_no_want_but_its_tiles_are_kept() {
    let scene = Scene::new().id();
    let mut lamp = light(LightType::Point, Vec3::new(0.0, 0.0, -3.0), 1.0);
    let cells = u64::from(faces(&lamp) * (MAX_TILE / MIN_TILE).pow(2));
    let mut slots = ShadowSlots::default();
    let view_proj = rusty_scene::Camera::new(Vec3::ZERO, -90.0, 0.0).build_view_projection(1.0);
    let frame = Frame {
        lights: &[(lamp, true)],
        ids: &[0],
        view_proj,
        eye: Vec3::ZERO,
        size: AtlasSize::UNSAID,
        reach: Reach::ENDLESS,
    };
    slots.plan(Some(scene), &frame, |_| true);
    let none = CaptureTiles::default();
    let lit = want(&[lamp], &mut slots, &none);
    assert_eq!((lit.now, lit.kept), (cells, cells));
    lamp.intensity = 0.0;
    let dark = want(&[lamp], &mut slots, &none);
    assert_eq!((dark.now, dark.kept), (0, cells));
    assert!(slots.of_scene(Scene::new().id()).is_none(), "another's");
}
