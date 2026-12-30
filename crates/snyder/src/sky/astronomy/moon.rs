use glam::DVec3;

use super::frame::{spherical, Frame};
use super::refraction::Refraction;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moon {
    pub direction: DVec3,
    /// How much of its disc the sun lights: 0 is a new moon, 1 a full one.
    pub illuminated: f64,
    /// A unit vector across the disc, from its middle to that of its lit edge.
    pub lit_side: DVec3,
    /// Its light over the sun's, above the air.
    pub strength: f64,
}

/// Over the sun.
pub fn of_magnitude(magnitude: f64) -> f64 {
    10.0_f64.powf(-0.4 * (magnitude + 26.74))
}

/// Meeus 47.A's largest terms: multiples of D, M, M' and F; then 1e-6° of longitude and metres
/// of distance.
const LONGITUDE_DISTANCE: [([i8; 4], f64, f64); 27] = [
    ([0, 0, 1, 0], 6_288_774.0, -20_905_355.0),
    ([2, 0, -1, 0], 1_274_027.0, -3_699_111.0),
    ([2, 0, 0, 0], 658_314.0, -2_955_968.0),
    ([0, 0, 2, 0], 213_618.0, -569_925.0),
    ([0, 1, 0, 0], -185_116.0, 48_888.0),
    ([0, 0, 0, 2], -114_332.0, -3_149.0),
    ([2, 0, -2, 0], 58_793.0, 246_158.0),
    ([2, -1, -1, 0], 57_066.0, -152_138.0),
    ([2, 0, 1, 0], 53_322.0, -170_733.0),
    ([2, -1, 0, 0], 45_758.0, -204_586.0),
    ([0, 1, -1, 0], -40_923.0, -129_620.0),
    ([1, 0, 0, 0], -34_720.0, 108_743.0),
    ([0, 1, 1, 0], -30_383.0, 104_755.0),
    ([2, 0, 0, -2], 15_327.0, 10_321.0),
    ([0, 0, 1, 2], -12_528.0, 0.0),
    ([0, 0, 1, -2], 10_980.0, 79_661.0),
    ([4, 0, -1, 0], 10_675.0, -34_782.0),
    ([0, 0, 3, 0], 10_034.0, -23_210.0),
    ([4, 0, -2, 0], 8_548.0, -21_636.0),
    ([2, 1, -1, 0], -7_888.0, 24_208.0),
    ([2, 1, 0, 0], -6_766.0, 30_824.0),
    ([1, 0, -1, 0], -5_163.0, -8_379.0),
    ([1, 1, 0, 0], 4_987.0, -16_675.0),
    ([2, -1, 1, 0], 4_036.0, -12_831.0),
    ([2, 0, 2, 0], 3_994.0, -10_445.0),
    ([4, 0, 0, 0], 3_861.0, -11_650.0),
    ([2, 0, -3, 0], 3_665.0, 14_403.0),
];

/// Meeus 47.B's, in 1e-6° of latitude.
const LATITUDE: [([i8; 4], f64); 15] = [
    ([0, 0, 0, 1], 5_128_122.0),
    ([0, 0, 1, 1], 280_602.0),
    ([0, 0, 1, -1], 277_693.0),
    ([2, 0, 0, -1], 173_237.0),
    ([2, 0, -1, 1], 55_413.0),
    ([2, 0, -1, -1], 46_271.0),
    ([2, 0, 0, 1], 32_573.0),
    ([0, 0, 2, 1], 17_198.0),
    ([2, 0, 1, -1], 9_266.0),
    ([0, 0, 2, -1], 8_822.0),
    ([2, -1, 0, -1], 8_216.0),
    ([2, 0, -2, -1], 4_324.0),
    ([2, 0, 1, 1], 4_200.0),
    ([2, 1, 0, -1], -3_359.0),
    ([2, -1, -1, 1], 2_463.0),
];

pub(super) fn seen(frame: &Frame, refraction: &Refraction, sun: DVec3) -> Moon {
    let geocentric = geocentric(frame);
    let seen = frame.horizon * geocentric - DVec3::Y * frame.observer_km;
    let to_sun = (frame.horizon * (sun - geocentric)).normalize();
    let direction = refraction.lift(seen.normalize());
    let phase_cos = to_sun.dot(-seen.normalize()).clamp(-1.0, 1.0);
    Moon {
        direction,
        illuminated: (1.0 + phase_cos) / 2.0,
        lit_side: to_sun
            .reject_from_normalized(direction)
            .normalize_or(direction.any_orthonormal_vector()),
        strength: strength(phase_cos.acos().to_degrees(), seen.length()),
    }
}

/// In km, equatorial of the date.
pub(super) fn geocentric(frame: &Frame) -> DVec3 {
    let t = frame.centuries;
    let mean_longitude = 218.316_447_7 + (481_267.881_234_21 - 0.001_578_6 * t) * t;
    let arguments = [
        297.850_192_1 + (445_267.111_403_4 - 0.001_881_9 * t) * t,
        357.529_109_2 + (35_999.050_290_9 - 0.000_153_6 * t) * t,
        134.963_396_4 + (477_198.867_505_5 + 0.008_741_4 * t) * t,
        93.272_095_0 + (483_202.017_523_3 - 0.003_653_9 * t) * t,
    ];
    let angle = |of: &[i8; 4]| {
        let degrees: f64 = of
            .iter()
            .zip(arguments)
            .map(|(n, a)| f64::from(*n) * a)
            .sum();
        degrees.to_radians()
    };
    // The Earth's orbit grows rounder, and the terms in the sun's anomaly shrink with it.
    let round = 1.0 - 0.002_516 * t - 0.000_007_4 * t * t;
    let fading = |of: &[i8; 4]| round.powi(i32::from(of[1].abs()));
    let (mut longitude, mut distance, mut latitude) = (0.0, 0.0, 0.0);
    for (of, sine, cosine) in &LONGITUDE_DISTANCE {
        longitude += sine * fading(of) * angle(of).sin();
        distance += cosine * fading(of) * angle(of).cos();
    }
    for (of, sine) in &LATITUDE {
        latitude += sine * fading(of) * angle(of).sin();
    }
    let longitude = (mean_longitude + longitude * 1e-6).to_radians() + frame.nutation;
    let toward = spherical(longitude, (latitude * 1e-6).to_radians());
    frame.ecliptic * toward * (385_000.56 + distance / 1000.0)
}

impl Moon {
    /// A mean one's strength.
    pub fn full() -> f64 {
        strength(0.0, MEAN_KM)
    }
}

const MEAN_KM: f64 = 384_400.0;

/// Allen's magnitude by phase angle, in degrees.
fn strength(phase: f64, distance_km: f64) -> f64 {
    let magnitude = -12.73 + 0.026 * phase + 4e-9 * phase.powi(4);
    of_magnitude(magnitude) * (MEAN_KM / distance_km).powi(2)
}
