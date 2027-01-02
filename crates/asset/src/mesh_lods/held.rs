//! The points a piece is asked by: what would its loss leave far from the rest?

use glam::Vec3;

use super::cover::{Cover, Point};
use super::pieces::Pieces;
use super::source::Source;

/// Pieces only go within a level, so `far` holds until `nearest` does.
#[derive(Clone)]
pub(super) struct Held {
    pub point: Point,
    pub far: f32,
    pub nearest: Option<u32>,
    /// From a dropped piece.
    pub passed: bool,
}

impl Held {
    fn new(point: Point) -> Self {
        Self {
            point,
            far: 0.0,
            nearest: None,
            passed: false,
        }
    }

    pub fn ask(&mut self, gone: &[bool], cover: &Cover, own: u32) {
        if self.nearest.is_some_and(|n| !gone[n as usize]) {
            return;
        }
        let nearest = cover.nearest(self.point, own);
        self.far = nearest.as_ref().map_or(f32::INFINITY, |n| n.far);
        self.nearest = nearest.map(|n| n.piece);
    }
}

/// All over each piece.
pub(super) fn points(source: &Source, pieces: &Pieces) -> Vec<Vec<Held>> {
    let mut points = vec![Vec::new(); pieces.count()];
    for t in source.indices.chunks_exact(3) {
        let piece = pieces.piece(t) as usize;
        let bone = source.bone(t);
        let size = pieces.size(piece as u32);
        spread(source.corners(t), size, &mut |p| {
            points[piece].push((p, bone));
        });
    }
    let held = points.into_iter().map(|mut points| {
        let bits = |(p, bone): &Point| (p.to_array().map(f32::to_bits), *bone);
        points.sort_unstable_by_key(bits);
        points.dedup_by_key(|point| bits(point));
        points.into_iter().map(Held::new).collect()
    });
    held.collect()
}

/// Points over a triangle of a piece `size` across, none farther than about a quarter of that
/// from the next.
fn spread([a, b, c]: [Vec3; 3], size: f32, each: &mut impl FnMut(Vec3)) {
    let [ab, bc, ca] = [a.distance(b), b.distance(c), c.distance(a)];
    let long = ab.max(bc).max(ca);
    // The longest side first.
    let [a, b, c] = match long {
        l if l == ab => [a, b, c],
        l if l == bc => [b, c, a],
        _ => [c, a, b],
    };
    if long > size * 0.5 {
        let middle = (a + b) * 0.5;
        spread([a, middle, c], size, each);
        spread([middle, b, c], size, each);
        return;
    }
    [a, b, c].into_iter().for_each(&mut *each);
    if long > size * 0.25 {
        each((a + b + c) / 3.0);
    }
}
