//! The navmesh points a view may stand on, and the seeded few it picks.

use glam::Vec3;

use super::SEED;
use rusty_navigation::NavigationGraph;

/// A point every [`LATTICE`] metres on each polygon, on its surface.
pub(super) fn walkable(nav: &NavigationGraph) -> impl Iterator<Item = Vec3> + '_ {
    nav.polygon_tiles().flat_map(move |(_, m)| {
        m.polys.iter().flat_map(move |p| {
            let corners: Vec<Vec3> = p
                .vertices()
                .iter()
                .map(|&v| m.world(m.verts[v as usize]))
                .collect();
            let (lo, hi) = corners.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), c| {
                (lo.min(*c), hi.max(*c))
            });
            let steps =
                |a: f32, b: f32| ((a / LATTICE).ceil() as i32)..=((b / LATTICE).floor() as i32);
            let points =
                steps(lo.z, hi.z).flat_map(move |z| steps(lo.x, hi.x).map(move |x| (x, z)));
            let inside = move |q: Vec3| {
                let n = corners.len();
                let side = |i: usize| {
                    let (a, b) = (corners[i], corners[(i + 1) % n]);
                    (b.x - a.x) * (q.z - a.z) - (q.x - a.x) * (b.z - a.z)
                };
                (0..n).all(|i| side(i) < 0.0) || (0..n).all(|i| side(i) > 0.0)
            };
            let at =
                move |(x, z): (i32, i32)| Vec3::new(x as f32 * LATTICE, lo.y, z as f32 * LATTICE);
            points
                .map(at)
                .filter(move |&q| inside(q))
                .filter_map(move |q| nav.sample_position(q, 1.0))
        })
    })
}

/// Metres between the navmesh points a view may stand on.
const LATTICE: f32 = 1.0;

pub(super) fn seeded(nav: &NavigationGraph, floors: usize, n: usize) -> Vec<Vec3> {
    let mut state = SEED;
    let mut picked: Vec<usize> = Vec::new();
    while picked.len() < n.min(floors) {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        let at = ((z ^ (z >> 31)) % floors as u64) as usize;
        if !picked.contains(&at) {
            picked.push(at);
        }
    }
    let reach = picked.iter().max().map_or(0, |&i| i + 1);
    let mut points = vec![None; picked.len()];
    for (i, centre) in walkable(nav).enumerate().take(reach) {
        if let Some(k) = picked.iter().position(|&p| p == i) {
            points[k] = Some(centre);
        }
    }
    points.into_iter().flatten().collect()
}
