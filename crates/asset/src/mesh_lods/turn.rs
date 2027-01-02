use glam::Vec3;

use super::deviation::Tree;
use super::source::Source;

/// Past the nearest surface, what may still be a vertex's own: at a hard edge two faces are as
/// near.
const BESIDE: f32 = 1.1;

/// The most the normal of a vertex `gone` from `tree`'s level turns there, `least` at the least.
pub(super) fn of(source: &Source, tree: &Tree, gone: &[bool], least: f32) -> f32 {
    let speck = tree.span() * 1e-5;
    let used = source
        .indices
        .iter()
        .collect::<std::collections::BTreeSet<_>>();
    let dropped = used
        .into_iter()
        .filter(|&&i| gone[source.welded[i as usize] as usize]);
    dropped.fold(least, |worst, &i| {
        let (p, normal) = (Vec3::from(source.positions[i as usize]), source.normal(i));
        let reach = tree.farther(p, 0.0).sqrt() * BESIDE + speck;
        let mut turn = f32::MAX;
        tree.near(p, reach * reach, |(t, of)| {
            let [a, b, c] = nearest(p, t);
            let [na, nb, nc] = of.map(|v| source.normal(v));
            let here = (na * a + nb * b + nc * c).normalize_or_zero();
            turn = turn.min(here.distance(normal));
        });
        // None near: a surface no number reaches.
        if turn > 2.0 {
            worst
        } else {
            worst.max(turn)
        }
    })
}

/// How much of each corner the triangle's nearest point to `p` is.
fn nearest(p: Vec3, &[a, b, c]: &[Vec3; 3]) -> [f32; 3] {
    let normal = (b - a).cross(c - a);
    let long = normal.length_squared();
    let share = |s: Vec3, e: Vec3| (e - s).cross(p - s).dot(normal) / long;
    let [u, v, w] = [share(b, c), share(c, a), share(a, b)];
    if long.is_normal() && u.min(v).min(w) >= 0.0 {
        return [u, v, w];
    }
    let side = |s: Vec3, e: Vec3| {
        let along = (p - s).dot(e - s) / (e - s).length_squared();
        let along = if along.is_finite() {
            along.clamp(0.0, 1.0)
        } else {
            0.0
        };
        (p.distance_squared(s + (e - s) * along), along)
    };
    let (ab, bc, ca) = (side(a, b), side(b, c), side(c, a));
    match ab.0.min(bc.0).min(ca.0) {
        d if d == ab.0 => [1.0 - ab.1, ab.1, 0.0],
        d if d == bc.0 => [0.0, 1.0 - bc.1, bc.1],
        _ => [ca.1, 0.0, 1.0 - ca.1],
    }
}
