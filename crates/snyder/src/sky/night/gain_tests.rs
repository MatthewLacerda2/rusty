use glam::{DVec3, Vec3};

use super::gain::{gain, sunk, NIGHT};
use crate::sky::Air;

fn at(height: f64) -> DVec3 {
    let (up, level) = height.to_radians().sin_cos();
    DVec3::new(level, up, 0.0)
}

#[test]
fn nothing_is_gained_while_any_of_the_sun_shows() {
    for (altitude, set) in [(0.0, -0.28), (10_000.0, -3.47)] {
        let air = Air::new(altitude, 1.0, Vec3::splat(0.3));
        let [up, showing, gone] = [30.0, set + 0.04, set - 1.0].map(|h| sunk(&air, at(h)));
        assert_eq!((up, showing), (0.0, 0.0), "at {altitude} m");
        assert!((0.9..1.1).contains(&gone), "{gone} at {altitude} m");
    }
    assert_eq!(gain(0.0), 1.0);
    assert!((gain(18.0) / NIGHT - 1.0).abs() < 1e-9 && gain(80.0) == gain(18.0));
}

/// Two bakes a minute apart: the sun sinks a quarter of a degree at most.
#[test]
fn a_later_dusk_is_darker_and_never_jumps() {
    let air = Air::new(0.0, 1.0, Vec3::splat(0.3));
    let zenith = |step: i32| {
        let sun = at(-0.25 * f64::from(step));
        let gain = gain(sunk(&air, sun));
        (gain, air.dome(sun, 1.0).radiance(DVec3::Y).y * gain as f32)
    };
    let mut last = zenith(0);
    for step in 1..=72 {
        let next = zenith(step);
        assert!(
            next.0 >= last.0 && next.0 < 1.25 * last.0,
            "{step}: {next:?}"
        );
        assert!(next.1 < last.1, "{step}: {next:?} after {last:?}");
        last = next;
    }
}
