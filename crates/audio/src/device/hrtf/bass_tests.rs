//! The bass: a head does almost nothing to it, whatever the measuring speaker did.

use glam::Vec3;

use super::set_tests::{at, gain, set};

#[test]
fn bass_keeps_the_level_it_has_at_250_hz_in_both_ears() {
    let directions = [
        Vec3::Z,
        Vec3::NEG_Z,
        Vec3::Y,
        Vec3::NEG_Y,
        Vec3::X,
        Vec3::NEG_X,
    ];
    for rate in [48_000u32, 44_100] {
        let set = set(rate);
        for direction in directions {
            let (l, r, _) = at(&set, direction);
            let db = |ear: &[f32], hz: f32| 20.0 * gain(ear, hz, rate as f32).log10();
            let near = if db(&l, 250.0) >= db(&r, 250.0) {
                &l
            } else {
                &r
            };
            let level = db(near, 250.0);
            for hz in [40.0, 60.0, 100.0, 150.0] {
                for (ear, name) in [(&l, "left"), (&r, "right")] {
                    let off = db(ear, hz) - level;
                    assert!(
                        off.abs() < 1.0,
                        "{rate} Hz, {direction}, {name} at {hz}: {off} dB"
                    );
                }
            }
        }
    }
}
