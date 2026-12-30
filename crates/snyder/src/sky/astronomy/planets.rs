use glam::{DMat3, DVec3};

use super::frame::{arcsec, Frame};
use super::refraction::Refraction;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Planet {
    pub direction: DVec3,
    /// Visual, above the air. Saturn's leaves out its rings, up to one more.
    pub magnitude: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Planets {
    pub venus: Planet,
    pub mars: Planet,
    pub jupiter: Planet,
    pub saturn: Planet,
}

/// Meeus 41, the Almanac's since 1984: one au from sun and eye, then what the phase angle's
/// powers add.
const VENUS_DIMS: [f64; 4] = [-4.40, 0.000_9, 0.000_239, -0.000_000_65];
const MARS_DIMS: [f64; 4] = [-1.52, 0.016, 0.0, 0.0];
const JUPITER_DIMS: [f64; 4] = [-9.40, 0.005, 0.0, 0.0];
const SATURN_DIMS: [f64; 4] = [-8.88, 0.0, 0.0, 0.0];

/// A Kepler orbit in J2000's ecliptic after Standish, *Approximate Positions of the Planets*
/// (JPL): semi-major axis (au), eccentricity, then inclination and the longitudes of the mean,
/// the perihelion and the node (degrees); and what each gains in a century.
struct Orbit([f64; 6], [f64; 6]);

const VENUS: Orbit = Orbit(
    [
        0.723_335_66,
        0.006_776_72,
        3.394_676_05,
        181.979_099_50,
        131.602_467_18,
        76.679_842_55,
    ],
    [
        0.000_003_90,
        -0.000_041_07,
        -0.000_788_90,
        58_517.815_387_29,
        0.002_683_29,
        -0.277_694_18,
    ],
);
const EARTH: Orbit = Orbit(
    [
        1.000_002_61,
        0.016_711_23,
        -0.000_015_31,
        100.464_571_66,
        102.937_681_93,
        0.0,
    ],
    [
        0.000_005_62,
        -0.000_043_92,
        -0.012_946_68,
        35_999.372_449_81,
        0.323_273_64,
        0.0,
    ],
);
const MARS: Orbit = Orbit(
    [
        1.523_710_34,
        0.093_394_10,
        1.849_691_42,
        -4.553_432_05,
        -23.943_629_59,
        49.559_538_91,
    ],
    [
        0.000_018_47,
        0.000_078_82,
        -0.008_131_31,
        19_140.302_684_99,
        0.444_410_88,
        -0.292_573_43,
    ],
);
const JUPITER: Orbit = Orbit(
    [
        5.202_887_00,
        0.048_386_24,
        1.304_396_95,
        34.396_440_51,
        14.728_479_83,
        100.473_909_09,
    ],
    [
        -0.000_116_07,
        -0.000_132_53,
        -0.001_837_14,
        3_034.746_127_75,
        0.212_526_68,
        0.204_691_06,
    ],
);
const SATURN: Orbit = Orbit(
    [
        9.536_675_94,
        0.053_861_79,
        2.485_991_87,
        49.954_244_23,
        92.598_878_31,
        113.662_424_48,
    ],
    [
        -0.001_250_60,
        -0.000_509_91,
        0.001_936_09,
        1_222.493_622_01,
        -0.418_972_16,
        -0.288_677_94,
    ],
);

const CENTURIES_PER_LIGHT_AU: f64 = 0.005_775_518_3 / 36_525.0;

pub(super) fn seen(frame: &Frame, refraction: &Refraction) -> Planets {
    let t = frame.centuries;
    let earth = EARTH.at(t);
    let turn = frame.stars * DMat3::from_rotation_x(arcsec(84_381.448));
    let look = |orbit: &Orbit, dims: [f64; 4]| {
        let late = (orbit.at(t) - earth).length() * CENTURIES_PER_LIGHT_AU;
        let from_sun = orbit.at(t - late);
        let from_eye = from_sun - earth;
        let phase = from_sun.angle_between(from_eye).to_degrees();
        let far = 5.0 * (from_sun.length() * from_eye.length()).log10();
        Planet {
            direction: refraction.lift((turn * from_eye).normalize()),
            magnitude: dims[0] + far + phase * (dims[1] + phase * (dims[2] + phase * dims[3])),
        }
    };
    Planets {
        venus: look(&VENUS, VENUS_DIMS),
        mars: look(&MARS, MARS_DIMS),
        jupiter: look(&JUPITER, JUPITER_DIMS),
        saturn: look(&SATURN, SATURN_DIMS),
    }
}

impl Orbit {
    /// Around the sun, in au.
    fn at(&self, t: f64) -> DVec3 {
        let element = |i: usize| self.0[i] + self.1[i] * t;
        let (axis, e) = (element(0), element(1));
        let [tilt, mean, perihelion, node] = [2, 3, 4, 5].map(|i| element(i).to_radians());
        let eccentric = eccentric_anomaly(mean - perihelion, e);
        let in_plane = DVec3::new(
            axis * (eccentric.cos() - e),
            axis * (1.0 - e * e).sqrt() * eccentric.sin(),
            0.0,
        );
        DMat3::from_rotation_z(node)
            * DMat3::from_rotation_x(tilt)
            * DMat3::from_rotation_z(perihelion - node)
            * in_plane
    }
}

/// Kepler's equation by Newton's method, a fixed five steps: exact for orbits this round.
fn eccentric_anomaly(mean: f64, e: f64) -> f64 {
    (0..5).fold(mean, |x, _| {
        x - (x - e * x.sin() - mean) / (1.0 - e * x.cos())
    })
}
