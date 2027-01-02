//! How far a level lies from the pieces it dropped. Their insides count: a pane's corners touch the
//! frame that stays, and its middle is a hole.

use glam::Vec3;

use super::cover::Cover;
use super::pieces::Pieces;
use super::source::Source;

/// Of the distance found, and of a triangle: where the search for its farthest point stops.
const NEAR_ENOUGH: f32 = 0.05;
const FINEST: f32 = 1.0 / 32.0;

/// The farthest any surface of the pieces `gone` lies from `level`, or half the width one showed;
/// `least` at the least. Infinite where nothing is left near one.
pub(super) fn error(
    (source, pieces): (&Source, &Pieces),
    gone: &[bool],
    level: &[Vec<u32>],
    least: f32,
) -> f32 {
    if !gone.contains(&true) {
        return least;
    }
    let cover = Cover::of(source, pieces, level);
    let widths = pieces.shown().iter().zip(gone);
    let widths = widths.filter(|(_, gone)| **gone).map(|(width, _)| *width);
    let mut worst = widths.fold(least, f32::max);
    // Whole boxes first: most need no closer look.
    let mut near = vec![false; pieces.count()];
    for piece in (0..near.len()).filter(|&p| gone[p] && !source.is_skinned()) {
        let (low, high) = pieces.bounds(piece as u32);
        let middle = (low + high) * 0.5;
        if let Some(nearest) = cover.nearest((middle, 0), piece as u32) {
            let corners = (0..8).map(|side| corner((low, high), side));
            near[piece] = nearest.covers(corners) <= worst;
        }
    }
    for t in source.indices.chunks_exact(3) {
        let piece = pieces.piece(t);
        if !gone[piece as usize] || near[piece as usize] {
            continue;
        }
        let (corners, bone) = (source.corners(t), source.bone(t));
        for corner in corners {
            let Some(nearest) = cover.nearest((corner, bone), piece) else {
                return f32::INFINITY;
            };
            worst = worst.max(nearest.far);
        }
        let mut open = vec![corners];
        let finest = around(&corners).1 * FINEST;
        while let Some(part) = open.pop() {
            let (middle, reach) = around(&part);
            let Some(nearest) = cover.nearest((middle, bone), piece) else {
                return f32::INFINITY;
            };
            worst = worst.max(nearest.far);
            let most = nearest.covers(part);
            let most = most.min(nearest.far + reach);
            if most > worst * (1.0 + NEAR_ENOUGH) && reach > finest {
                let [a, b, c] = part;
                let [ab, bc, ca] = [(a + b) * 0.5, (b + c) * 0.5, (c + a) * 0.5];
                open.extend([[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]]);
            }
        }
    }
    worst
}

pub(super) fn corner((low, high): (Vec3, Vec3), side: u32) -> Vec3 {
    Vec3::select(
        glam::BVec3::new(side & 1 > 0, side & 2 > 0, side & 4 > 0),
        high,
        low,
    )
}

/// A triangle's middle, and how far its corners are from it.
fn around(t: &[Vec3; 3]) -> (Vec3, f32) {
    let middle = (t[0] + t[1] + t[2]) / 3.0;
    let reach = t.iter().map(|c| c.distance(middle)).fold(0.0, f32::max);
    (middle, reach)
}
