use super::*;

fn seen_at(height: f64) -> DVec3 {
    let (up, level) = height.to_radians().sin_cos();
    DVec3::new(0.6 * level, up, -0.8 * level)
}

fn lift(altitude: f64, height: f64) -> f64 {
    let lifted = Refraction::at(altitude).lift(seen_at(height));
    assert!((lifted.length() - 1.0).abs() < 1e-12, "at {height}");
    lifted.y.asin().to_degrees() - height
}

/// The USNO's tables take 34' at the horizon; NREL's *Solar Position Algorithm* (TP-560-34302,
/// table A5.1) 0.016332° at 39.872046° and 820 mbar, an altitude of 1830 m.
#[test]
fn the_lift_is_the_published_one() {
    assert!((lift(0.0, -34.0 / 60.0) - 34.0 / 60.0).abs() < 0.015);
    assert!((lift(1830.14, 39.872_046) - 0.016_332).abs() < 0.001);
}

#[test]
fn the_lift_has_no_step_and_dies_overhead_and_underfoot() {
    for i in 0..3600 {
        let height = f64::from(i) * 0.05 - 90.0;
        let (here, next) = (lift(0.0, height), lift(0.0, height + 0.05));
        assert!((-1e-9..0.7).contains(&here), "{here} at {height}");
        assert!((here - next).abs() < 0.04, "a step at {height}");
    }
    for still in [DVec3::Y, DVec3::NEG_Y] {
        assert_eq!(Refraction::at(0.0).lift(still), still);
    }
}
