use glam::Vec3;

use super::{Net, Node, Piece};
use crate::{Opening, Point};

impl Net {
    /// The last opening passed from one place to another by `way`, whole as a search gives it;
    /// where two scenes are joined counts as one. `None` for a way that stays in one zone.
    pub fn last_opening(&self, from: Vec3, way: &[Node], to: Vec3) -> Option<Vec3> {
        let last = way.len().checked_sub(1)?;
        if let Some(beside) = self.passed_beside(way[last], to) {
            return Some(beside);
        }
        for k in (0..=last).rev() {
            let at = self.at(way[k])?;
            let before = match k {
                0 => from,
                _ => self.at(way[k - 1])?,
            };
            let after = match way.get(k + 1) {
                Some(&next) => self.at(next)?,
                None => to,
            };
            let gate = self.gate(way[k]);
            if gate.is_some_and(|o| o.side(before) != o.side(after)) {
                return Some(at);
            }
            if k > 0 && way[k - 1].stamp != way[k].stamp {
                return Some((before + at) * 0.5);
            }
        }
        self.passed_beside(way[0], from)
    }

    /// The opening between `node` and a place it sees from the next zone: the boxes of two zones
    /// overlap, so a place may see a point of the wrong one.
    fn passed_beside(&self, node: Node, place: Vec3) -> Option<Vec3> {
        let (piece, zone, point) = self.point(node)?;
        if point.gate.is_some() {
            return None;
        }
        let edge = piece.paths.from.cell;
        let mut openings = piece.paths.openings.iter();
        let passed =
            openings.find(|o| o.zones.contains(&zone) && o.parts(point.at, place, edge))?;
        let far = |s: &Vec3| s.distance_squared(place);
        let spots = passed.spots.iter().copied();
        spots.min_by(|a, b| far(a).total_cmp(&far(b)))
    }

    fn gate(&self, node: Node) -> Option<&Opening> {
        let (piece, _, point) = self.point(node)?;
        piece.paths.openings.get(point.gate?.opening as usize)
    }

    fn point(&self, node: Node) -> Option<(&Piece, u32, &Point)> {
        let piece = self.piece(node.stamp)?;
        let home = piece.homes.get(node.at as usize)?[0]?;
        let zone = piece.paths.zones.get(home.zone as usize)?;
        Some((piece, home.zone, zone.points.get(home.seat as usize)?))
    }
}
