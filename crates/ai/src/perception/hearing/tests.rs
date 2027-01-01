mod late;
mod life;
mod pace;
mod ways;

use std::cell::Cell;
use std::sync::Arc;

use glam::{Mat4, Vec3};
use rusty_acoustics::net::Net;
use rusty_acoustics::{Face, Gate, Opening, Point, SoundPaths, Zone};
use rusty_components::{AIPerceptionComponent, HearingMode, PerceptionUpdate};
use rusty_scene::Scene;

use super::{tell, Air, Noise, Noises};
use crate::perception::{drain_updates, report_noise};

/// Rooms of 10 m along x, 4 m high, a doorway in each wall between at `DOOR_Z`.
const DOOR_Z: f32 = 2.0;

fn rooms(n: usize) -> Arc<SoundPaths> {
    let mut paths = SoundPaths::default();
    for room in 0..n {
        let min = Vec3::new(room as f32 * 10.0, 0.0, 0.0);
        let amid = |z: f32| Point {
            at: min + Vec3::new(5.0, 1.5, z),
            gate: None,
        };
        paths.zones.push(Zone {
            min,
            max: min + Vec3::new(10.0, 4.0, 10.0),
            points: vec![amid(2.5), amid(7.5)],
            ..Zone::default()
        });
    }
    for wall in 1..n {
        let at = Vec3::new(wall as f32 * 10.0, 1.5, DOOR_Z);
        let opening = wall as u32 - 1;
        paths.openings.push(Opening {
            zones: [opening, opening + 1],
            width: 1.0,
            faces: vec![Face {
                min: at - Vec3::new(0.0, 1.5, 0.5),
                max: at + Vec3::new(0.0, 0.5, 0.5),
                way: Vec3::X,
            }],
            spots: vec![at],
        });
        let gate = Some(Gate { opening, spot: 0 });
        for zone in &mut paths.zones[wall - 1..=wall] {
            zone.points.push(Point { at, gate });
        }
    }
    for zone in &mut paths.zones {
        let n = zone.points.len() as u32;
        let pairs = (0..n).flat_map(|a| (a + 1..n).map(move |b| (a, b)));
        zone.links = pairs.filter_map(|(a, b)| zone.link(a, b)).collect();
    }
    Arc::new(paths)
}

/// A wall every 10 m along x but for its doorway, and a floor at y = 4.
fn is_walled(a: Vec3, b: Vec3) -> bool {
    let through_floor = (a.y - 4.0) * (b.y - 4.0) < 0.0;
    through_floor
        || (1..10).map(|k| k as f32 * 10.0).any(|x| {
            let part = (x - a.x) / (b.x - a.x);
            let z = a.z + (b.z - a.z) * part;
            part > 0.0 && part < 1.0 && (z - DOOR_Z).abs() >= 0.5
        })
}

struct Level {
    scene: Scene,
    net: Net,
    noises: Noises,
    offset: Vec3,
    rays: Cell<usize>,
}

impl Level {
    fn new(n: usize) -> Self {
        let mut scene = Scene::new();
        scene.set_playing(true);
        scene.sound_paths = Some(rooms(n));
        let mut level = Self {
            scene,
            net: Net::default(),
            noises: Noises::default(),
            offset: Vec3::ZERO,
            rays: Cell::new(0),
        };
        level.follow();
        level
    }

    fn follow(&mut self) {
        let loaded: Vec<_> = self.scene.sound_paths.iter().collect();
        self.net.follow(&loaded);
    }

    /// Its ear 1.5 m over `x, z`.
    fn bot(&mut self, x: f32, z: f32, mode: HearingMode, range: f32) -> u32 {
        let id = self.scene.add_entity("bot".to_string());
        self.scene.world.transform_mut(id).unwrap().position = Vec3::new(x, 0.0, z);
        let p = AIPerceptionComponent {
            hearing_mode: mode,
            hearing_range: range,
            eye_height: 1.5,
            ..Default::default()
        };
        self.scene.world.set_ai_perception(id, Some(p));
        id
    }

    /// How many heard it in the call.
    fn noise(&mut self, x: f32, z: f32, instigator: Option<u32>) -> usize {
        let noise = Noise {
            point: Vec3::new(x, 1.5, z),
            loudness: 1.0,
            instigator,
            tag: "shot".to_string(),
        };
        report_noise(&mut self.scene, &mut self.noises, noise)
    }

    /// The door of the wall at `x`.
    fn door(&mut self, x: f32, open: bool) {
        let size = Vec3::new(0.4, 4.0, 1.2);
        let place = || Mat4::from_translation(Vec3::new(x, 1.5, DOOR_Z));
        self.net.set_door(x as u32, open, Vec3::ZERO, size, place);
    }

    /// What a tick's answers raised.
    fn tick(&mut self) -> Vec<(u32, PerceptionUpdate)> {
        let walls = |a: Vec3, b: Vec3, _: &[u32]| {
            self.rays.set(self.rays.get() + 1);
            is_walled(a + self.offset, b + self.offset)
        };
        let air = Air {
            net: &self.net,
            offset: self.offset,
            walls: &walls,
        };
        let heard = self.noises.serve(&self.scene, air);
        tell(&mut self.scene, heard);
        drain_updates(&mut self.scene)
    }
}
