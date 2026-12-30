use std::f64::consts::TAU;
use std::sync::OnceLock;

use super::*;
use crate::sky::air::toward;
use crate::sky::{Moment, Place};
use rusty_core::color::luminance;

const CUMULUS: [f64; 3] = [0.0, 1.0, 0.0];
const NOON: &str = "2026-06-21T12:00Z";
const DARK: &str = "2026-08-13T00:00Z";

fn noises() -> &'static Noises {
    // lint: allow(test-static-write) one constant value whoever fills it first
    static NOISES: OnceLock<Noises> = OnceLock::new();
    NOISES.get_or_init(Noises::new)
}

fn asked(cover: f64, shares: [f64; 3], seed: u64) -> Asked {
    Asked {
        cover,
        shares,
        darkness: 0.4,
        seed,
        rows: 64,
        ground: Vec3::splat(0.3),
        city: DVec3::ZERO,
    }
}

fn with<R>(asked: &Asked, time: &str, look: impl FnOnce(&Clouds, DVec3) -> R) -> R {
    let place = Place::new(45.0, 0.0, 0.0).unwrap();
    let almanac = Almanac::new(&place, &Moment::parse(time).unwrap());
    let air = Air::new(0.0, 1.0, asked.ground);
    look(&Clouds::new(&air, &almanac, asked, noises()), almanac.sun)
}

/// Rings of views from one height to another in degrees, evenly over the sky between.
fn views(low: f64, high: f64) -> impl Iterator<Item = DVec3> {
    let [low, high] = [low, high].map(|height| height.to_radians().sin());
    (0..1600).map(move |i| {
        let up = low + (high - low) * (f64::from(i / 40) + 0.5) / 40.0;
        toward(up.acos(), TAU * f64::from(i % 40) / 40.0)
    })
}

/// Over five seeds, one of them of all three kinds.
fn covers(cover: f64) {
    let air = Air::new(0.0, 1.0, Vec3::splat(0.3));
    for seed in 0..5 {
        let shares = [CUMULUS, [0.3, 0.5, 0.2]][usize::from(seed == 4)];
        let mut decks = decks(&asked(cover, shares, seed), noises());
        cover::set(&air, &mut decks, cover);
        let covered = views(30.0, 90.0).filter(|view| {
            let left = decks.iter().map(|(deck, _)| {
                let ray = cover::ray(&air, deck, *view).unwrap();
                deck.march(&ray, Vec3::Y).left
            });
            left.product::<f32>() < 0.9
        });
        let got = covered.count() as f64 / 1600.0;
        assert!((got - cover).abs() < 0.05, "{got} for {cover}, seed {seed}");
    }
}

// Three, to run at once.
#[test]
fn a_few_clouds_cover_the_share_asked_for() {
    covers(0.3);
}

#[test]
fn half_a_sky_of_clouds_covers_the_share_asked_for() {
    covers(0.5);
}

#[test]
fn a_cloudy_sky_covers_the_share_asked_for() {
    covers(0.7);
}

#[test]
fn a_full_cover_has_no_hole_down_to_the_horizon() {
    for (kind, most) in [(0, 0.3), (1, 0.3), (2, 0.9)] {
        let mut shares = [0.0; 3];
        shares[kind] = 1.0;
        let thinnest = with(&asked(1.0, shares, 3), NOON, |clouds, _| {
            views(0.1, 90.0)
                .map(|view| clouds.over(view).left)
                .fold(0.0, f32::max)
        });
        assert!(thinnest < most, "kind {kind}: {thinnest}");
    }
}

/// The mean luminance of the clouds that hide the sky between two heights.
fn brightness(clouds: &Clouds, low: f64, high: f64) -> f32 {
    let seen = views(low, high).map(|view| clouds.over(view));
    let opaque: Vec<_> = seen
        .filter(|veil| veil.left < 0.01)
        .map(|veil| luminance(veil.light))
        .collect();
    opaque.iter().sum::<f32>() / opaque.len() as f32
}

#[test]
fn a_darker_cloud_is_greyer_underneath_and_never_black() {
    let under = |darkness| {
        let asked = Asked {
            darkness,
            ..asked(1.0, CUMULUS, 1)
        };
        with(&asked, NOON, |clouds, _| brightness(clouds, 40.0, 90.0))
    };
    let [thin, thick] = [0.0, 1.0].map(under);
    let broken = with(&asked(0.5, CUMULUS, 1), NOON, |clouds, _| {
        brightness(clouds, 5.0, 30.0)
    });
    assert!(thick > 0.04 && thick < 0.6 * thin, "{thick} beside {thin}");
    assert!(broken > 1.3 * thick, "a lit side: {broken} over {thick}");
}

#[test]
fn a_thin_cloud_is_brightest_toward_the_sun() {
    let cirrus = asked(1.0, [0.0, 0.0, 1.0], 1);
    let [near, far] = with(&cirrus, NOON, |clouds, sun| {
        let across = sun.any_orthonormal_vector();
        [0.12, 0.7].map(|off| luminance(clouds.over((sun + across * off).normalize()).light))
    });
    assert!(near > 2.0 * far, "{near} beside {far}");
}

#[test]
fn a_light_is_dimmed_by_the_cloud_round_it() {
    let straight = |cover, seed| {
        with(&asked(cover, CUMULUS, seed), NOON, |clouds, sun| {
            clouds.straight(sun)
        })
    };
    assert!(straight(1.0, 0) < 1e-3);
    let broken: Vec<_> = (0..4).map(|seed| straight(0.4, seed)).collect();
    assert!(broken.iter().all(|left| (0.0..=1.0).contains(left)));
    assert!(broken.iter().any(|left| *left > 0.5), "{broken:?}");
    // Partly hidden, and not all or nothing.
    assert!(
        broken.iter().any(|left| (0.02..0.98).contains(left)),
        "{broken:?}"
    );
}

#[test]
fn a_moonless_cloud_is_dark_and_a_city_lights_it_from_below() {
    let under = |city| {
        let asked = Asked {
            city: DVec3::splat(city),
            ..asked(1.0, CUMULUS, 1)
        };
        with(&asked, DARK, |clouds, _| brightness(clouds, 40.0, 90.0))
    };
    let (dark, lit) = (under(0.0), under(1e-6));
    assert!(dark > 1e-10 && dark < 2e-9, "under the airglow: {dark}");
    assert!((3e-7..1.1e-6).contains(&lit), "{lit}");
}

#[test]
fn a_low_sun_lights_the_clouds_red() {
    let red = |time| {
        with(&asked(1.0, CUMULUS, 1), time, |clouds, _| {
            let light = clouds.over(DVec3::new(0.6, 0.8, 0.0)).light;
            light.x / light.z
        })
    };
    let [noon, dusk] = [NOON, "2026-06-21T19:35Z"].map(red);
    assert!(dusk > 3.0 * noon, "{dusk} beside {noon}");
}
