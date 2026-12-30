use std::f32::consts::PI;

use glam::{Quat, Vec3, Vec3Swizzles};

use super::{solids, walled, Spaces};
use crate::placement::six_levels::streets;

/// Metres: coarser than `CELL`, for time.
const COARSE: f32 = 0.5;
/// From a street's middle to the next crossing's.
const HALF: f32 = 15.0;

/// The streets seen from above, straight, whichever way they were built.
struct Streets {
    found: Spaces,
    turn: Quat,
}

impl Streets {
    fn turned(turn: f32) -> Self {
        Self {
            found: Spaces::find(&solids(&streets(turn)), COARSE).expect("streets"),
            turn: Quat::from_rotation_y(turn),
        }
    }

    fn at(&self, x: f32, z: f32) -> Option<usize> {
        self.found.at(self.turn * Vec3::new(x, 1.5, z))
    }

    /// The space at each street's middle and each crossing's, in one order.
    fn places(&self) -> Vec<usize> {
        let of = |k: i32| (k % 5 - 2, k / 5 - 2);
        // Where both are even a tower stands.
        let open = (0..25).map(of).filter(|(x, z)| x % 2 != 0 || z % 2 != 0);
        open.map(|(x, z)| self.at(x as f32 * HALF, z as f32 * HALF).expect("open air"))
            .collect()
    }
}

#[test]
fn each_street_and_each_crossing_is_a_space_however_they_are_turned() {
    let both = [0.0, PI / 6.0].map(Streets::turned);
    for s in &both {
        let mut all = s.places();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), 16, "12 streets and 4 crossings");
        let whole = walled(&s.found).iter().filter(|s| s.volume > 100.0).count();
        assert_eq!(whole, 16, "{:?}", s.found.spaces);
    }
    for (a, b) in both[0].places().into_iter().zip(both[1].places()) {
        let [a, b] = [(&both[0], a), (&both[1], b)].map(|(s, k)| &s.found.spaces[k]);
        // A turned wall takes up to a cell at each side, and a crossing's mouths move by more.
        let crossing = (a.max - a.min).xz().max_element() < HALF;
        let cells = if crossing { 3.0 } else { 2.0 };
        let off = (a.width - b.width).abs();
        assert!(off <= cells * COARSE, "{a:?} {b:?}");
    }
    // Part of a cell of width moves a mouth by more than a cell, so a few may.
    let seen = (-56..=56).flat_map(|i| (-56..=56).map(move |j| (i, j)));
    let points: Vec<(f32, f32)> = seen
        .map(|(i, j)| (i as f32 * COARSE + 0.1, j as f32 * COARSE + 0.1))
        .filter(|&(x, z)| both[1].at(x, z).is_some())
        .collect();
    let off = |cells: i32| points.iter().filter(|&&p| !alike(&both, p, cells)).count();
    assert!(points.len() > 5000, "{}", points.len());
    assert!(off(1) * 25 < points.len(), "{} of {}", off(1), points.len());
    assert_eq!(off(4), 0, "2 m off");
}

/// Whether the turned space at a point is the straight one so many cells about it.
fn alike([straight, turned]: &[Streets; 2], (x, z): (f32, f32), cells: i32) -> bool {
    let (from, to) = (straight.places(), turned.places());
    let there = turned.at(x, z);
    let near = (-cells..=cells).flat_map(|a| (-cells..=cells).map(move |b| (a, b)));
    near.map(|(a, b)| straight.at(x + a as f32 * COARSE, z + b as f32 * COARSE))
        .filter_map(|here| from.iter().position(|&f| Some(f) == here))
        .any(|k| Some(to[k]) == there)
}
