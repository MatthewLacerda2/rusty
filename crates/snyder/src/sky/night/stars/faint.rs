use glam::DVec3;
use rusty_core::random::Random;

use super::{Star, NAKED_EYE};
use crate::sky::night::milky_way::galactic;

/// The magnitude of the faintest catalogue star.
const FAINTEST: f64 = 6.5;

/// Made-up stars for those `count` asks for past the naked eye's: each fainter than the last, as
/// real ones grow in number (tenfold in two magnitudes), and denser toward the Milky Way.
pub fn past_the_catalogue(count: u32, seed: u64) -> impl Iterator<Item = Star> {
    let mut random = Random::new(seed ^ 0x5374_6172);
    let to_equator = galactic().transpose();
    (NAKED_EYE..count).map(move |rank| {
        let [x, y, z] = (to_equator * near_the_plane(&mut random)).to_array();
        Star {
            place: [
                y.atan2(x).to_degrees().rem_euclid(360.0),
                z.clamp(-1.0, 1.0).asin().to_degrees(),
            ],
            magnitude: FAINTEST + 2.0 * (f64::from(rank + 1) / f64::from(NAKED_EYE)).log10(),
            color_index: random.range_f64(-0.1, 1.5),
        }
    })
}

fn near_the_plane(random: &mut Random) -> DVec3 {
    loop {
        let up = random.range_f64(-1.0, 1.0);
        let round = random.range_f64(0.0, std::f64::consts::TAU);
        let dense = 0.25 + 0.75 * (-up.asin().abs() / 0.25).exp();
        if random.value() < dense {
            let level = (1.0 - up * up).sqrt();
            return DVec3::new(level * round.cos(), level * round.sin(), up);
        }
    }
}
