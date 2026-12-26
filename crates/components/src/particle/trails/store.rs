//! Sim state: points outlive particles. At `ratio` 1 an emitter holds at most
//! `2 × max_particles` trails.

use std::collections::{BTreeMap, BTreeSet};

use glam::Vec3;

use super::ParticleTrails;
use crate::particle::Particle;

pub const TRAIL_POINTS: usize = 32;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TrailRef {
    #[default]
    Undecided,
    None,
    At(u64),
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Point {
    position: Vec3,
    time: f32,
    /// Recorded segments ending here.
    weight: u32,
}

#[derive(Clone, Debug, Default)]
pub struct TrailStore {
    trails: BTreeMap<u64, Vec<Point>>,
    next: u64,
    clock: f32,
    /// `ratio`'s remainder: no draw from the seeded stream.
    share: f32,
}

impl TrailStore {
    pub fn len(&self) -> usize {
        self.trails.len()
    }

    pub fn is_empty(&self) -> bool {
        self.trails.is_empty()
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Oldest first.
    pub fn points(&self, at: TrailRef) -> impl Iterator<Item = Vec3> + '_ {
        let trail = match at {
            TrailRef::At(key) => self.trails.get(&key),
            _ => None,
        };
        trail.into_iter().flatten().map(|p| p.position)
    }

    /// Head first, from a live particle. `heads` is scratch.
    pub fn walk<'a>(
        &'a self,
        particles: &'a [Particle],
        heads: &'a mut Vec<(u64, u32)>,
    ) -> impl Iterator<Item = impl Iterator<Item = Vec3> + 'a> + 'a {
        heads.clear();
        heads.extend((0..).zip(particles).filter_map(|(i, p)| match p.trail {
            TrailRef::At(key) => Some((key, i)),
            _ => None,
        }));
        // Of two particles claiming a trail, the later heads it.
        heads.sort_unstable();
        let heads = &*heads;
        self.trails.iter().map(move |(&key, points)| {
            let after = heads.partition_point(|&(k, _)| k <= key);
            let head = after.checked_sub(1).map(|i| heads[i]);
            let head = head.filter(|&(k, _)| k == key);
            let head = head.map(|(_, i)| particles[i as usize].position);
            let recorded = points.iter().rev().map(|p| p.position);
            head.into_iter().chain(recorded)
        })
    }

    pub fn paths(&self, particles: &[Particle]) -> Vec<Vec<Vec3>> {
        let mut heads = Vec::new();
        let paths = self.walk(particles, &mut heads);
        paths.map(Iterator::collect).collect()
    }

    /// Once a tick, before recording.
    pub fn advance(&mut self, dt: f32) {
        if self.trails.is_empty() {
            self.clock = 0.0;
        }
        self.clock += dt;
    }

    /// Before the move, so a trail starts at birth.
    pub fn adopt(&mut self, config: &ParticleTrails, particles: &mut [Particle]) {
        if config.ratio <= 0.0 {
            return;
        }
        for p in particles {
            if p.trail == TrailRef::Undecided {
                self.decide(config.ratio, p);
                self.push(config, p);
            }
        }
    }

    fn decide(&mut self, ratio: f32, p: &mut Particle) {
        self.share += ratio.min(1.0);
        p.trail = if self.share >= 1.0 {
            self.share -= 1.0;
            TrailRef::At(self.open())
        } else {
            TrailRef::None
        };
    }

    fn open(&mut self) -> u64 {
        self.next += 1;
        self.trails.insert(self.next, Vec::new());
        self.next
    }

    pub fn push(&mut self, config: &ParticleTrails, p: &Particle) {
        let TrailRef::At(key) = p.trail else { return };
        let Some(points) = self.trails.get_mut(&key) else {
            return;
        };
        let mut head = Point {
            position: p.position,
            time: self.clock,
            weight: 1,
        };
        let n = points.len();
        let near = config.min_vertex_distance;
        let anchored = n >= 2 && points[n - 2].position.distance(p.position) < near;
        match points.last_mut() {
            Some(last) if anchored => {
                head.weight = last.weight;
                *last = head;
            }
            _ => {
                points.reserve_exact(TRAIL_POINTS + 1 - n);
                points.push(head);
            }
        }
        if points.len() > TRAIL_POINTS {
            thin(points);
        }
    }

    /// After every script has moved what it moves.
    pub fn record(&mut self, config: &ParticleTrails, particles: &mut [Particle], cap: usize) {
        if config.ratio <= 0.0 {
            // Keys restart: a kept one would be reused.
            particles
                .iter_mut()
                .for_each(|p| p.trail = TrailRef::Undecided);
            self.clear();
            return;
        }
        let mut owned = BTreeSet::new();
        for p in particles {
            match p.trail {
                TrailRef::Undecided => self.decide(config.ratio, p),
                // Gone, or listed twice by a script.
                TrailRef::At(key) if !self.trails.contains_key(&key) || owned.contains(&key) => {
                    p.trail = TrailRef::At(self.open());
                }
                _ => {}
            }
            if let TrailRef::At(key) = p.trail {
                owned.insert(key);
                self.push(config, p);
            }
        }
        let oldest = self.clock - config.time;
        self.trails.retain(|key, points| {
            let expired = points.iter().take_while(|p| p.time < oldest).count();
            points.drain(..expired);
            owned.contains(key) || points.len() >= 2
        });
        let mut over = (self.trails.len() - owned.len()).saturating_sub(cap);
        self.trails.retain(|key, _| {
            let drop = over > 0 && !owned.contains(key);
            over -= usize::from(drop);
            !drop
        });
    }

    pub fn carry(&mut self, f: impl Fn(Vec3) -> Vec3) {
        for p in self.trails.values_mut().flatten() {
            p.position = f(p.position);
        }
    }
}

/// Oldest of the coarsest inner points: the tail keeps its reach.
fn thin(points: &mut Vec<Point>) {
    let inner = 1..points.len() - 2;
    let cost = |i: &usize| points[*i].weight + points[*i + 1].weight;
    if let Some(i) = inner.min_by_key(cost) {
        let gone = points.remove(i);
        points[i].weight += gone.weight;
    }
}
