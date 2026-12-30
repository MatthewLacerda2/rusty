use std::f64::consts::TAU;

use glam::DVec3;
use rusty_core::random::Random;

use super::Star;
use crate::sky::night::milky_way::galactic;

/// Every star the naked eye sees under a dark sky, down to magnitude 6.5, over the whole sky.
pub const NAKED_EYE: u32 = 9_100;

/// How many stars the real sky has down to each magnitude.
const COUNTS: [(f64, f64); 9] = [
    (1.0, -1.46),
    (4.0, -0.05),
    (15.0, 1.0),
    (48.0, 2.0),
    (171.0, 3.0),
    (513.0, 4.0),
    (1_602.0, 5.0),
    (4_800.0, 6.0),
    (NAKED_EYE as f64, 6.5),
];

/// The naked eye's stars by spectral class, from B to M: the share of each, and its B-V.
const CLASSES: [(f64, [f64; 2]); 6] = [
    (0.20, [-0.25, -0.03]),
    (0.22, [-0.03, 0.29]),
    (0.13, [0.29, 0.57]),
    (0.14, [0.57, 0.95]),
    (0.25, [0.95, 1.45]),
    (0.06, [1.45, 1.75]),
];

/// The seed's stars, the brightest first: a smaller `count` is the start of a larger one's.
pub fn stars(count: u32, seed: u64) -> impl Iterator<Item = Star> {
    let mut random = Random::new(seed ^ 0x5374_6172);
    let to_equator = galactic().transpose();
    (1..=count).map(move |rank| {
        let magnitude = magnitude(f64::from(rank));
        let [x, y, z] = (to_equator * place(&mut random, magnitude)).to_array();
        Star {
            place: [
                y.atan2(x).to_degrees().rem_euclid(360.0),
                z.clamp(-1.0, 1.0).asin().to_degrees(),
            ],
            magnitude,
            color_index: color_index(&mut random),
        }
    })
}

/// Of the `rank`th brightest; past the naked eye's there are tenfold in two magnitudes.
fn magnitude(rank: f64) -> f64 {
    let next = COUNTS.partition_point(|(count, _)| *count < rank);
    match (COUNTS.get(next.max(1) - 1), COUNTS.get(next.max(1))) {
        (Some((from, bright)), Some((to, dim))) => {
            bright + (dim - bright) * (rank / from).ln() / (to / from).ln()
        }
        _ => 6.5 + 2.0 * (rank / f64::from(NAKED_EYE)).log10(),
    }
}

/// In the galaxy's axes: the fainter, the farther off, and the more of them near its plane.
fn place(random: &mut Random, magnitude: f64) -> DVec3 {
    let crowded = 0.75 * (magnitude / 8.0).clamp(0.0, 1.0);
    loop {
        let up = random.range_f64(-1.0, 1.0);
        let round = random.range_f64(0.0, TAU);
        let near = (-up.asin().abs() / 0.25).exp();
        if random.value() < 1.0 - crowded * (1.0 - near) {
            let level = (1.0 - up * up).sqrt();
            return DVec3::new(level * round.cos(), level * round.sin(), up);
        }
    }
}

fn color_index(random: &mut Random) -> f64 {
    let mut pick = random.value();
    let class = CLASSES.iter().find(|(share, _)| {
        pick -= share;
        pick < 0.0
    });
    let [blue, red] = class.unwrap_or(&CLASSES[0]).1;
    random.range_f64(blue, red)
}
