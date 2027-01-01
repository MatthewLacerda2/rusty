use std::cmp::Ordering;
use std::collections::BinaryHeap;

use glam::Vec3;

use crate::{Face, Opening, Point, SoundPaths};

/// Inside a wall a place sees none of many.
const LOOKS: usize = 64;
/// Metres.
const LEAST_BLEND: f32 = 1.0;
/// Metres.
const AS_NEAR: f32 = 1e-3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub zone: usize,
    /// Metres, to the point it sees.
    pub far: f32,
}

struct Near {
    far: f32,
    zone: usize,
    point: usize,
}

impl Ord for Near {
    /// The greatest is the nearest.
    fn cmp(&self, other: &Self) -> Ordering {
        let far = other.far.total_cmp(&self.far);
        far.then_with(|| (other.zone, other.point).cmp(&(self.zone, self.point)))
    }
}

impl PartialOrd for Near {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Near {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Near {}

impl SoundPaths {
    /// The zone of the nearest point `at` sees, of those whose box holds it.
    pub fn place(&self, at: Vec3, mut sees: impl FnMut(Vec3) -> bool) -> Option<Place> {
        // A cell a wall touches is in no zone.
        let edge = self.from.cell * 1.5;
        let mut near = Vec::new();
        for (zone, z) in self.zones.iter().enumerate() {
            if at.cmpge(z.min - edge).all() && at.cmple(z.max + edge).all() {
                let far = |p: &Point| p.at.distance_squared(at);
                let points = z.points.iter().map(far).enumerate();
                near.extend(points.map(|(point, far)| Near { far, zone, point }));
            }
        }
        let mut near = BinaryHeap::from(near);
        let mut hidden = None;
        let mut looks = 0;
        while looks < LOOKS {
            let first = near.pop()?;
            let point = self.zones[first.zone].points[first.point];
            // The two zones of an opening hold the same one.
            if hidden == Some(point.at) {
                continue;
            }
            if sees(point.at) {
                return Some(Place {
                    zone: self.across(at, first.zone, &point),
                    far: first.far.sqrt(),
                });
            }
            hidden = Some(point.at);
            looks += 1;
        }
        None
    }

    /// A point may be seen from the zone beside its own.
    fn across(&self, at: Vec3, zone: usize, point: &Point) -> usize {
        let crossed =
            |o: &&Opening| o.other(zone).is_some() && o.parts(at, point.at, self.from.cell);
        let opening = match point.gate {
            Some(gate) => self.openings.get(gate.opening as usize),
            None => self.openings.iter().find(crossed),
        };
        opening.map_or(zone, |o| o.side(at))
    }

    /// Each zone heard at a place in `zone`, and its part of 1: near an opening the zone across
    /// has some, in its middle half.
    pub fn shares(&self, at: Vec3, zone: usize) -> Vec<(usize, f32)> {
        let mut met = vec![(zone, 1.0_f32)];
        let mut next = 0;
        while let Some(&(from, part)) = met.get(next) {
            next += 1;
            for o in &self.openings {
                let Some(to) = o.other(from) else { continue };
                let part = part * o.passes(at);
                if part <= 0.0 {
                    continue;
                }
                match met.iter().position(|m| m.0 == to) {
                    Some(k) if met[k].1 >= part => {}
                    Some(k) => {
                        met[k].1 = part;
                        next = next.min(k);
                    }
                    None => met.push((to, part)),
                }
            }
        }
        met.sort_unstable_by_key(|m| m.0);
        let all: f32 = met.iter().map(|m| m.1).sum();
        met.iter_mut().for_each(|m| m.1 /= all);
        met
    }
}

impl Opening {
    fn other(&self, zone: usize) -> Option<usize> {
        let [a, b] = self.zones.map(|z| z as usize);
        match zone {
            z if z == a => Some(b),
            z if z == b => Some(a),
            _ => None,
        }
    }

    fn far(&self, at: Vec3) -> f32 {
        let far = self.faces.iter().map(|f| f.far(at));
        far.fold(f32::INFINITY, f32::min)
    }

    pub(crate) fn side(&self, at: Vec3) -> usize {
        let most = self.far(at) + AS_NEAR;
        let near = self.faces.iter().filter(|f| f.far(at) <= most);
        let past: f32 = near.map(|f| f.past(at)).sum();
        self.zones[usize::from(past > 0.0)] as usize
    }

    pub(crate) fn parts(&self, a: Vec3, b: Vec3, edge: f32) -> bool {
        self.faces.iter().any(|f| f.parts(a, b, edge))
    }

    /// Of the zone across, to 1 of this one.
    fn passes(&self, at: Vec3) -> f32 {
        let part = |f: &Face| {
            let wide = match self.faces.len() {
                1 => self.width,
                _ => f.across().min(self.width),
            };
            let most = wide.max(LEAST_BLEND) * 0.5;
            0.5 * (1.0 - f.far(at) / most).max(0.0)
        };
        let part = self.faces.iter().map(part).fold(0.0, f32::max);
        part / (1.0 - part)
    }
}

impl Face {
    fn far(&self, at: Vec3) -> f32 {
        at.distance(at.clamp(self.min, self.max))
    }

    fn across(&self) -> f32 {
        let size = self.max - self.min;
        size.x.max(size.z)
    }

    fn past(&self, at: Vec3) -> f32 {
        (at - (self.min + self.max) * 0.5).dot(self.way)
    }

    fn parts(&self, a: Vec3, b: Vec3, edge: f32) -> bool {
        let (from, to) = (self.past(a), self.past(b));
        if (from > 0.0) == (to > 0.0) {
            return false;
        }
        let at = a + (b - a) * (from / (from - to));
        at.cmpge(self.min - edge).all() && at.cmple(self.max + edge).all()
    }
}

#[cfg(test)]
#[path = "rooms_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "rooms_corner_tests.rs"]
mod corner_tests;
