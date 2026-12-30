//! The light after its first bounce, against integrals worked apart from this code.

use glam::{DVec3, Vec3};

use super::light_tests::{clear, toward};
use super::medium::GROUND_KM;
use super::{Air, SUN_INTENSITY};

fn off(ours: DVec3, apart: DVec3) -> f64 {
    (ours / apart - 1.0).abs().max_element()
}

/// Most of a deep twilight has bounced twice or more, out of a thin band at the horizon. Red and
/// blue, from 32 rings of directions round every point.
#[test]
fn a_dusk_holds_the_light_of_the_band_at_the_horizon() {
    let air = clear();
    let seen = |sun, view| air.dome(toward(sun, 0.0), 1.0).radiance(view).as_dvec3();
    let across = toward(5.0, 180.0);
    for (seen, apart) in [
        (seen(-5.0, across).x, 3.7e-5),
        (seen(-6.0, across).x, 1.5e-5),
        (seen(-9.0, DVec3::Y).x, 3.6e-7),
        (seen(-9.0, DVec3::Y).z, 8.8e-7),
    ] {
        assert!((seen / apart - 1.0).abs() < 0.08, "{seen:e} for {apart:e}");
    }
}

/// The ground straight under an eye, with the air between them taken out.
#[test]
fn the_sky_lights_the_ground_the_same_however_high_the_eye() {
    let lit = |altitude: f64, height: f64| {
        let mut air = Air::new(altitude, 1.0, Vec3::splat(0.3));
        let light = toward(height, 0.0);
        let below = |air: &Air| air.dome(light, 1.0).bounces(DVec3::NEG_Y)[1];
        let grey = below(&air);
        air.tables.medium.ground = DVec3::ZERO;
        let overhead = |radius| air.tables.transmittance.toward(radius, 1.0);
        let left = overhead(GROUND_KM) / overhead(air.eye);
        (grey - below(&air)) / left * std::f64::consts::PI / 0.3 * SUN_INTENSITY
    };
    // The sun's 0.95 on level ground and the sky's 0.224.
    let noon = lit(0.0, 60.0).z;
    assert!((noon - 1.174).abs() < 0.02, "{noon}");
    for height in [60.0, 5.0, -5.0] {
        let low = lit(0.0, height);
        for altitude in [3_000.0, 12_000.0, 20_000.0] {
            let high = lit(altitude, height);
            assert!(off(high, low) < 0.01, "{high} at {altitude} m, {low} at 0");
        }
    }
}

/// Nothing past a table's nodes shows: a dusk falls evenly from one tenth of a degree to the next.
#[test]
fn a_dusk_falls_without_steps() {
    let air = clear();
    let lights: Vec<f64> = (0..=100)
        .map(|i| toward(-2.0 - f64::from(i) / 10.0, 0.0).y)
        .map(|up| air.skylight.at(up).z.ln())
        .collect();
    let falls: Vec<f64> = lights.windows(2).map(|w| w[0] - w[1]).collect();
    assert!(
        falls.iter().all(|fall| (0.0..0.2).contains(fall)),
        "{falls:?}"
    );
}
