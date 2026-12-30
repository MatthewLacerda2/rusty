use super::*;
use crate::ibl::reflection_probes::MAX_REFLECTION_PROBES;

fn unpack(p: u32) -> (u32, u32, f32, f32) {
    let w = |bits: u32| (bits & 255) as f32 / 255.0;
    (p & 255, (p >> 8) & 255, w(p >> 16), w(p >> 24))
}

#[test]
fn the_sky_alone_is_zero() {
    assert_eq!(pack_blend(None), 0);
}

#[test]
fn two_probes_and_their_weights_round_trip() {
    let blend = ProbeBlend {
        first: MAX_REFLECTION_PROBES - 1,
        first_weight: 0.75,
        second: Some(4),
        second_weight: 0.25,
    };
    let (a, b, wa, wb) = unpack(pack_blend(Some(blend)));
    assert_eq!((a, b), (255, 4), "the last slot fits");
    assert!((wa - 0.75).abs() < 4e-3 && (wb - 0.25).abs() < 4e-3);
}

#[test]
fn one_probe_leaves_the_second_weightless() {
    let blend = ProbeBlend {
        first: 0,
        first_weight: 1.0,
        second: None,
        second_weight: 0.0,
    };
    assert_eq!(unpack(pack_blend(Some(blend))), (0, 0, 1.0, 0.0));
}

#[test]
fn two_probes_that_cover_an_object_leave_the_sky_nothing() {
    for k in 0..=1000 {
        let first_weight = k as f32 / 1000.0;
        let blend = ProbeBlend {
            first: 1,
            first_weight,
            second: Some(2),
            second_weight: 1.0 - first_weight,
        };
        let packed = pack_blend(Some(blend));
        assert_eq!((packed >> 16 & 255) + (packed >> 24), 255, "{first_weight}");
    }
}
