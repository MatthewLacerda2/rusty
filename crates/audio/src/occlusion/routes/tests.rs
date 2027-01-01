mod glide;
mod heard;
mod late;
mod life;
mod modes;

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use glam::{Mat4, Quat, Vec3};
use rusty_acoustics::{Face, Gate, Opening, Point, SoundPaths, Zone};
use rusty_components::AudioSourceComponent;

use crate::{AudioMaestro, Listener, MixEnv, Propagation, Solid, VoiceMix};

pub(super) const DT: f32 = 1.0 / 60.0;

/// Rooms of 10 m either side of a wall at x = 10 from `x0`, doorways at these z.
pub(super) fn paths(x0: f32, doors: &[f32]) -> Arc<SoundPaths> {
    let room = |x: f32| {
        let min = Vec3::new(x0 + x, 0.0, 0.0);
        let amid = |z: f32| Point {
            at: min + Vec3::new(5.0, 1.0, z),
            gate: None,
        };
        Zone {
            min,
            max: min + Vec3::new(10.0, 4.0, 10.0),
            points: vec![amid(2.5), amid(7.5)],
            ..Zone::default()
        }
    };
    let mut paths = SoundPaths {
        zones: vec![room(0.0), room(10.0)],
        ..SoundPaths::default()
    };
    for (opening, &z) in (0..).zip(doors) {
        let at = Vec3::new(x0 + 10.0, 1.0, z);
        paths.openings.push(Opening {
            zones: [0, 1],
            width: 1.0,
            // One flat face across the wall at x0 + 10, as wide as the doorway.
            faces: vec![Face {
                min: Vec3::new(x0 + 10.0, 0.0, z - 0.5),
                max: Vec3::new(x0 + 10.0, 2.0, z + 0.5),
                way: Vec3::new(10.0, 0.0, 0.0),
            }],
            spots: vec![at],
        });
        let gate = Some(Gate { opening, spot: 0 });
        let point = Point { at, gate };
        paths.zones.iter_mut().for_each(|r| r.points.push(point));
    }
    for zone in &mut paths.zones {
        let n = zone.points.len() as u32;
        let pairs = (0..n).flat_map(|a| (a + 1..n).map(move |b| (a, b)));
        zone.links = pairs.filter_map(|(a, b)| zone.link(a, b)).collect();
    }
    Arc::new(paths)
}

pub(super) fn sheet(at: f32) -> Solid {
    Solid {
        enter: at,
        exit: at,
        slant: 1.0,
        blocking: 1.0,
    }
}

pub(super) struct Level {
    pub maestro: AudioMaestro,
    /// Rays cast to find routes.
    pub rays: Rc<Cell<usize>>,
    /// What the World is behind the authored places by.
    pub shift: Rc<Cell<Vec3>>,
    pub ear: Vec3,
    /// Radians from looking along +x, to the right.
    pub yaw: f32,
    pub source: AudioSourceComponent,
    pub at: Vec3,
}

impl Level {
    /// One wall at x = 10 with these doorways, a metre wide.
    pub fn new(doors: &'static [f32]) -> Self {
        let mut level = Self::bare(doors);
        level
            .maestro
            .routes_mut()
            .net_mut()
            .follow(&[&paths(0.0, doors)]);
        level
    }

    pub fn bare(doors: &'static [f32]) -> Self {
        let (rays, shift) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(Vec3::ZERO)));
        let moved = Rc::clone(&shift);
        let hit = move |a: Vec3, b: Vec3| {
            let (a, b) = (a + moved.get(), b + moved.get());
            let part = (10.0 - a.x) / (b.x - a.x);
            let z = a.z + (b.z - a.z) * part;
            let open = doors.iter().any(|d| (d - z).abs() < 0.5);
            (part > 0.0 && part < 1.0 && !open).then(|| part * a.distance(b))
        };
        let walls = hit.clone();
        let cast = Rc::clone(&rays);
        let mut maestro = AudioMaestro::default();
        maestro.set_propagation(Propagation::Paths);
        maestro.set_occluder(Box::new(move |a, b, _, _| {
            hit(a, b).map(sheet).into_iter().collect()
        }));
        maestro.set_walls(Box::new(move |a, b, _| {
            cast.set(cast.get() + 1);
            walls(a, b).is_some()
        }));
        Self {
            maestro,
            rays,
            shift,
            ear: Vec3::new(5.0, 1.0, 5.0),
            yaw: 0.0,
            source: AudioSourceComponent {
                clip: "radio.ogg".into(),
                spatial_blend: 1.0,
                final_distance: 60.0,
                ..Default::default()
            },
            at: Vec3::new(15.0, 1.0, 9.0),
        }
    }

    pub fn door(&mut self, id: u32, open: bool, z: f32) {
        let size = Vec3::new(0.4, 2.0, 1.2);
        let place = || Mat4::from_translation(Vec3::new(10.0, 1.0, z));
        let mut net = self.maestro.routes_mut().net_mut();
        net.set_door(id, open, Vec3::ZERO, size, place);
    }

    pub fn listener(&self) -> Listener {
        let turn = Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2 - self.yaw);
        Listener::from_transform(self.ear, turn)
    }

    pub fn play(&mut self) {
        self.maestro.listen_from(self.ear);
        let (source, at) = (self.source.clone(), self.at.to_array());
        self.maestro.play_source(1, &source, at, 0);
    }

    /// One tick of the sim and its push; what the voice then plays at.
    pub fn tick(&mut self) -> VoiceMix {
        self.push();
        self.mix()
    }

    pub fn push(&mut self) {
        let (source, at) = (self.source.clone(), self.at);
        let lookup = |_| Some((source.clone(), at));
        self.maestro.occlude(self.ear, DT, lookup);
        let env = MixEnv {
            listener: self.listener(),
            ..MixEnv::default()
        };
        self.maestro.apply_mix(&env, lookup);
    }

    pub fn ticks(&mut self, n: usize) -> Vec<VoiceMix> {
        (0..n).map(|_| self.tick()).collect()
    }

    pub fn mix(&self) -> VoiceMix {
        self.maestro.voice_mix(1).unwrap()
    }

    /// The route's points, neither end included.
    pub fn route(&self) -> Option<Vec<Vec3>> {
        let way = self.maestro.live_routes().pop()?;
        Some(way[1..way.len() - 1].to_vec())
    }
}
