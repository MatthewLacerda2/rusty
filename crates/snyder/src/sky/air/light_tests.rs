use glam::{DVec3, Vec3};

use super::medium::{climb, to_top, Medium, GROUND_KM};
use super::transmittance::Transmittance;
use super::{Air, GroundLight, SUN_INTENSITY};

pub fn clear() -> Air {
    Air::new(0.0, 1.0, Vec3::splat(0.3))
}

/// Degrees over the horizon and round from north.
pub fn toward(height: f64, bearing: f64) -> DVec3 {
    let (up, level) = height.to_radians().sin_cos();
    let (east, north) = bearing.to_radians().sin_cos();
    DVec3::new(level * east, up, -level * north)
}

/// Straight up the depth has a closed form: density times scale height, and the ozone's tent.
#[test]
fn what_is_left_of_an_overhead_sun_is_the_integral_of_the_air() {
    let medium = Medium {
        haze: 1.0,
        ground: DVec3::ZERO,
    };
    let depth = DVec3::new(5.802e-3, 13.558e-3, 33.1e-3) * 8.0
        + (3.996e-3 + 0.444e-3) * 1.2
        + DVec3::new(0.650e-3, 1.881e-3, 0.085e-3) * 15.0;
    let left = Transmittance::new(&medium).toward(GROUND_KM, 1.0);
    let off = (left - (-depth).exp()).abs().max_element();
    assert!(off < 0.002, "{left}");
}

/// Against 4000 steps along the ray itself: dust thins over little more than a kilometre.
#[test]
fn a_dusty_air_dims_the_sun_by_all_its_dust() {
    for (haze, height) in [(10.0, 5.0), (30.0, 5.0), (100.0, 5.0), (100.0, 60.0)] {
        let air = Air::new(0.0, haze, Vec3::splat(0.3));
        let up = toward(height, 0.0).y;
        let step = to_top(air.eye, up) / 4000.0;
        let depth: DVec3 = (0..4000)
            .map(|i| climb(air.eye, up, (f64::from(i) + 0.5) * step, 0.0, 0.0).0)
            .map(|radius| air.tables.medium.at(radius).extinction * step)
            .sum();
        let sun = air.ground_light(toward(height, 0.0), 1.0);
        let ours = (sun.color * sun.intensity).as_dvec3();
        let off = (ours / ((-depth).exp() * SUN_INTENSITY) - 1.0)
            .abs()
            .max_element();
        assert!(off < 0.02, "{off} at haze {haze}, {height} degrees");
    }
}

#[test]
fn a_low_sun_lights_the_ground_redder_and_dimmer() {
    let air = clear();
    let [high, low, moon] = [(60.0, 1.0), (5.0, 1.0), (60.0, 0.25)]
        .map(|(height, strength)| air.ground_light(toward(height, 90.0), strength));
    assert!((high.intensity - 1.4).abs() < 0.05, "a noon sun: {high:?}");
    assert!(low.intensity < 0.7 * high.intensity, "{low:?}");
    for light in [high, low] {
        assert!(light.color.x == 1.0 && light.color.x > light.color.y);
        assert!(light.color.y > light.color.z);
    }
    assert!(low.color.y < 0.7 * high.color.y && low.color.z < 0.3 * high.color.z);
    assert!((moon.intensity - 0.25 * high.intensity).abs() < 1e-6);
    assert!(moon.color.abs_diff_eq(high.color, 1e-6));
}

#[test]
fn the_light_goes_out_as_the_disc_sets() {
    let air = clear();
    let at = |height| air.ground_light(toward(height, 200.0), 1.0).intensity;
    let (up, half, sunk) = (at(0.27), at(0.0), at(-0.27));
    assert!(half > 0.3 * up && half < 0.6 * up, "{half} of {up}");
    assert_eq!(sunk, 0.0);
    let dark = GroundLight {
        color: Vec3::ONE,
        intensity: 0.0,
    };
    for light in [toward(-40.0, 0.0), DVec3::NEG_Y, DVec3::ZERO, DVec3::NAN] {
        assert_eq!(air.ground_light(light, 1.0), dark);
    }
}
