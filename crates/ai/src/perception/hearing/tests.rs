mod late;
mod life;
mod pace;
mod rooms;
mod through;
mod ways;

use std::cell::Cell;
use std::sync::Arc;

use glam::{Mat4, Vec3};
use rusty_acoustics::net::Net;
use rusty_acoustics::{Point, Solid};
use rusty_components::{AIPerceptionComponent, HearingMode, PerceptionUpdate};
use rusty_scene::Scene;

use rooms::{is_walled, rooms, DOOR_Z};

use super::{tell, Air, Noise, Noises};
use crate::perception::{drain_updates, report_noise};

struct Level {
    scene: Scene,
    net: Net,
    noises: Noises,
    offset: Vec3,
    rays: Cell<usize>,
    /// The blocking and metres of every wall.
    wall: (f32, f32),
    /// Rays cast to ask for it.
    asked: Cell<usize>,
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
            wall: (1.0, 0.0),
            asked: Cell::new(0),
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
        let solids = |a: Vec3, b: Vec3, _: &[u32]| {
            self.rays.set(self.rays.get() + 1);
            self.asked.set(self.asked.get() + 1);
            let wall = Solid {
                enter: 1.0,
                exit: 1.0 + self.wall.1,
                slant: 1.0,
                blocking: self.wall.0,
            };
            let met = is_walled(a + self.offset, b + self.offset);
            Vec::from_iter(met.then_some(wall))
        };
        let air = Air {
            net: &self.net,
            offset: self.offset,
            walls: &walls,
            solids: &solids,
        };
        let heard = self.noises.serve(&self.scene, air);
        tell(&mut self.scene, heard);
        drain_updates(&mut self.scene)
    }
}
