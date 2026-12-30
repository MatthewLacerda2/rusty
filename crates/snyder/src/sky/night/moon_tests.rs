use std::f64::consts::{PI, TAU};

use glam::{DVec3, Vec3};

use super::face::Face;
use super::moon::MoonDisc;
use crate::sky::air::{Patch, DISC_RADIUS};
use crate::sky::{Air, Almanac, Moment, Moon, Place};

fn almanac(moment: &str) -> Almanac {
    let place = Place::new(45.0, 0.0, 0.0).unwrap();
    Almanac::new(&place, &Moment::parse(moment).unwrap())
}

/// High in the south, lit from the right when it is not full.
fn moon(illuminated: f64, strength: f64) -> Moon {
    Moon {
        direction: DVec3::new(0.0, 0.6, 0.8),
        illuminated,
        lit_side: DVec3::NEG_X,
        strength,
    }
}

/// What it gives a surface that faces it, over every texel of a panorama.
fn cast(disc: &MoonDisc, width: u32) -> DVec3 {
    let step = TAU / f64::from(width);
    let mut whole = DVec3::ZERO;
    for y in 0..width / 2 {
        let down = [y, y + 1].map(|y| f64::from(y) * step);
        if disc.reaches(down) {
            let area = (down[0].cos() - down[1].cos()) * step;
            for x in 0..width {
                let round = [x, x + 1].map(|x| f64::from(x) * step - PI);
                whole += disc.over(&Patch { down, round }) * area;
            }
        }
    }
    whole
}

/// Full, half and a crescent, all over 20 degrees up.
#[test]
fn the_drawn_moon_adds_up_to_the_light_it_casts_at_every_phase_and_size() {
    let air = Air::new(0.0, 1.0, Vec3::splat(0.3));
    for (moment, phase) in [
        ("2026-12-24T00:00Z", 1.0),
        ("2026-12-17T18:00Z", 0.57),
        ("2026-06-18T18:00Z", 0.18),
    ] {
        let almanac = almanac(moment);
        let moon = &almanac.moon;
        assert!((moon.illuminated - phase).abs() < 0.05, "{moon:?}");
        assert!(moon.direction.y > 0.34, "{moon:?}");
        let light = air.ground_light(moon.direction, moon.strength);
        let want = (light.color * light.intensity).as_dvec3();
        let disc = MoonDisc::new(&air, &almanac);
        for width in [64, 1024, 4096] {
            let off = (cast(&disc, width) / want - 1.0).abs().max_element();
            assert!(off < 0.04, "{off} at {moment}, {width} wide");
        }
    }
}

/// `x` to the right and `y` up as the eye sees the disc, over its radius.
fn look(face: &Face, x: f64, y: f64) -> f64 {
    let (right, up) = (DVec3::NEG_X, DVec3::new(0.0, 0.8, -0.6));
    let at = DVec3::new(0.0, 0.6, 0.8) + (right * x + up * y) * DISC_RADIUS;
    face.shade(at.normalize())
}

#[test]
fn a_half_moon_is_lit_on_its_lit_side_and_faintly_by_the_earth_on_the_other() {
    let face = Face::new(&moon(0.5, 0.1 * Moon::full()), DVec3::Y);
    let (lit, dark) = (look(&face, 0.5, 0.0), look(&face, -0.5, 0.0));
    assert!(dark > 0.0 && dark < 1e-3 * lit, "{dark} {lit}");
    let new = Face::new(&moon(0.0, 2.8e-4 * Moon::full()), DVec3::Y);
    let full = Face::new(&moon(1.0, Moon::full()), DVec3::Y);
    let shine = look(&new, 0.0, 0.0) / look(&full, 0.0, 0.0);
    assert!((0.5e-4..2e-4).contains(&shine), "{shine}");
}

/// From the north, with the moon's north up: Mare Crisium is on the right, Imbrium on the upper
/// left, and the southern highlands have no sea.
#[test]
fn the_seas_are_where_the_eye_finds_them() {
    let face = Face::new(&moon(1.0, Moon::full()), DVec3::Y);
    let highlands = look(&face, 0.1, -0.75);
    for (x, y) in [(0.82, 0.29), (-0.23, 0.54), (0.51, 0.14)] {
        let sea = look(&face, x, y);
        assert!(sea < 0.75 * highlands, "{sea} {highlands} at {x}, {y}");
    }
    assert!(
        look(&face, -0.82, -0.29) > 0.75 * highlands,
        "no sea opposite Crisium"
    );
    let turned = Face::new(&moon(1.0, Moon::full()), DVec3::NEG_Y);
    assert!(
        look(&turned, -0.82, -0.29) < 0.75 * highlands,
        "from the south it is upside down"
    );
}

#[test]
fn a_new_moon_stays_no_brighter_than_a_full_one() {
    let full = Face::new(&moon(1.0, Moon::full()), DVec3::Y);
    let hair = Face::new(&moon(1e-4, 3e-4 * Moon::full()), DVec3::Y);
    let most = |face: &Face| {
        let edge = (0..100).map(|i| look(face, 1.0 - f64::from(i) * 3e-6, 0.0));
        edge.fold(0.0, f64::max)
    };
    assert!(most(&hair) > 0.0);
    assert!(most(&hair) < 3.0 * most(&full), "{}", most(&hair));
}
