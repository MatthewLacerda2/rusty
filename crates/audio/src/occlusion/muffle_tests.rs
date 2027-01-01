use super::*;
use crate::occlusion::{cast, VoiceOcclusion};
use glam::Vec3;

const PER_METRE: f32 = 12.0;

fn wall(enter: f32, exit: f32, blocking: f32) -> Solid {
    Solid {
        enter,
        exit,
        slant: 1.0,
        blocking,
    }
}

fn of(solids: &[Solid]) -> f32 {
    loss(&mut solids.to_vec(), PER_METRE)
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-3
}

#[test]
fn with_no_loss_a_metre_any_wall_sounds_as_it_did_before_materials() {
    for blocked in 0..=3 {
        let solids = |_: Vec3, to: Vec3| {
            // The targets are at x = 0.5, 0 and -0.5: as many of them are behind the wall.
            let ray = [0.5, 0.0, -0.5].iter().position(|x| near(to.x, *x));
            let hidden = ray.is_some_and(|i| i < blocked) && to.z > 9.0;
            Vec::from_iter(hidden.then(|| wall(2.0, 7.0, 1.0)))
        };
        let from = Vec3::ZERO;
        let side_free = |a: Vec3, b: Vec3| if a == from { solids(a, b) } else { Vec::new() };
        let m = cast(from, Vec3::Z * 10.0, 0.0, side_free);
        let share = blocked as f32 / 3.0;
        assert!(near(m.blocked, share), "{blocked}: {m:?}");
        assert!((m.gain() - (1.0 - share * 0.65)).abs() < 1e-5, "{m:?}");
        let was = 22_000.0 * (800.0_f32 / 22_000.0).powf(share);
        assert!((m.cutoff() / was - 1.0).abs() < 1e-4, "{m:?} {was}");
    }
}

#[test]
fn more_thickness_never_gives_less_muffle_nor_less_than_before() {
    let mut last = Muffle::by(WALL_LOSS);
    for cm in 0..1_000 {
        let m = Muffle::by(of(&[wall(1.0, 1.0 + cm as f32 / 100.0, 1.0)]));
        assert!(m.gain() <= last.gain() && m.cutoff() <= last.cutoff());
        assert!(m.gain() <= 0.350_001 && m.cutoff() <= 800.1, "{cm}: {m:?}");
        last = m;
    }
    assert!((last.cutoff() - 200.0).abs() < 0.1, "the floor: {last:?}");
}

#[test]
fn a_metre_of_concrete_takes_twelve_decibels_and_a_sheet_nine() {
    assert!(near(WALL_LOSS, 9.119));
    assert!(near(of(&[wall(3.0, 3.0, 1.0)]), 9.119));
    let metre = of(&[wall(3.0, 4.0, 1.0)]);
    assert!(near(metre, 21.119), "{metre}");
    let octaves = Muffle::by(metre).octaves - Muffle::by(WALL_LOSS).octaves;
    assert!(near(octaves, 12.0 / 9.0), "an octave per 9 dB: {octaves}");
    assert!(near(of(&[wall(3.0, 4.0, 0.5)]), 21.119 / 2.0));
}

#[test]
fn softer_materials_muffle_less_in_gain_and_cutoff() {
    let heard = [0.25, 0.5, 1.0].map(|k| Muffle::by(of(&[wall(1.0, 1.1, k)])));
    for pair in heard.windows(2) {
        assert!(pair[0].gain() > pair[1].gain() + 0.1, "{heard:?}");
        assert!(pair[0].cutoff() > pair[1].cutoff() * 1.5, "{heard:?}");
    }
}

#[test]
fn two_walls_apart_add_their_metres_and_the_harder_ones_material_once() {
    let both = of(&[wall(1.0, 2.0, 0.5), wall(5.0, 6.0, 1.0)]);
    assert!(near(both, 9.119 + 6.0 + 12.0), "{both}");
}

#[test]
fn metres_shared_count_once_at_the_higher_blocking_in_any_order() {
    let (soft, hard) = (wall(1.0, 3.0, 0.5), wall(2.0, 4.0, 1.0));
    // One metre at 0.5, two at 1.
    for pair in [[soft, hard], [hard, soft]] {
        assert!(near(of(&pair), 9.119 + 6.0 + 24.0), "{}", of(&pair));
    }
    let inside = of(&[wall(1.0, 4.0, 1.0), wall(2.0, 3.0, 1.0)]);
    assert!(near(inside, 9.119 + 36.0), "{inside}");
}

#[test]
fn a_wall_in_touching_pieces_sounds_as_one() {
    let slant = |s: f32, w: Solid| Solid { slant: s, ..w };
    let whole = of(&[slant(0.1, wall(1.0, 3.0, 1.0))]);
    assert!(near(whole, 9.119 + 2.4), "{whole}");
    // The second piece is met head on, at the seam.
    let pieces = [slant(0.1, wall(1.0, 2.0, 1.0)), wall(2.000_05, 3.0, 1.0)];
    assert!(near(of(&pieces), whole), "{}", of(&pieces));
}

#[test]
fn a_sheet_on_a_wall_leaves_it_the_walls_own_thickness() {
    let wall = Solid {
        slant: 0.5,
        ..wall(1.0, 3.0, 1.0)
    };
    let sheet = self::wall(1.0, 1.0, 1.0);
    assert!(near(of(&[sheet, wall]), 9.119 + 12.0));
}

#[test]
fn a_sheet_takes_the_old_gain_and_cutoff() {
    use crate::occlusion::{OCCLUDED_CUTOFF, OCCLUDED_GAIN};
    assert!((WALL_LOSS + 20.0 * OCCLUDED_GAIN.log10()).abs() < 1e-4);
    let sheet = Muffle::by(WALL_LOSS);
    assert!((sheet.gain() - OCCLUDED_GAIN).abs() < 1e-6);
    assert!((sheet.cutoff() - OCCLUDED_CUTOFF).abs() < 0.05, "{sheet:?}");
}

#[test]
fn nothing_in_the_way_takes_nothing() {
    assert_eq!(of(&[]), 0.0);
    assert_eq!(Muffle::by(0.0), Muffle::default());
    assert_eq!(Muffle::default().cutoff(), 22_000.0);
}

#[test]
fn a_change_of_material_alone_glides_and_lands() {
    let (glass, bunker) = (Muffle::by(2.0), Muffle::by(80.0));
    assert_eq!(glass.blocked, bunker.blocked);
    let mut v = VoiceOcclusion::at(glass);
    v.target = bunker;
    let mut last = v.value;
    for _ in 0..15 {
        v.step(1.0 / 60.0);
        let step = last.gain() - v.value.gain();
        assert!((0.0..0.07).contains(&step), "{step}");
        last = v.value;
    }
    assert_eq!(v.value, bunker, "in a quarter of a second");
}
