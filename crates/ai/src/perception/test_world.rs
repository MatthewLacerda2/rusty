//! Test hook: the arena this module's tests and `bench` build on;
//! `rusty-dev`'s bench reads its `PLAYER`.

use glam::Vec3;

use std::collections::BTreeSet;

use super::sight::{self, Target};
use super::{drain_updates, perceivers, settle, step, SightRays};
use rusty_components::{
    AIPerceptionComponent, ColliderComponent, ColliderShape, Memory, PerceptionUpdate,
};
use rusty_navigation::test_support::{add_box, add_floor};
use rusty_physics::PhysicsWorld;
use rusty_scene::Scene;

/// One fixed tick, seconds.
pub const DT: f32 = 1.0 / 60.0;
/// The layer targets stand on.
pub const PLAYER: u8 = 3;

pub struct Arena {
    pub scene: Scene,
    pub physics: PhysicsWorld,
    pub rays: SightRays,
}

impl Arena {
    pub fn new(build: impl FnOnce(&mut Scene)) -> Self {
        let mut scene = Scene::new();
        scene.set_playing(true);
        add_floor(&mut scene, -50.0, 50.0, -50.0, 50.0);
        build(&mut scene);
        let physics = PhysicsWorld::from_scene(&scene);
        Self {
            scene,
            physics,
            rays: SightRays::default(),
        }
    }

    pub fn step(&mut self, ticks: usize) {
        for _ in 0..ticks {
            step(&mut self.scene, Some(&self.physics), &mut self.rays, DT);
        }
    }

    /// One step on the rules before the mask prefilter: what the mask tests
    /// compare the engine against.
    pub fn step_reference(&mut self) {
        let ids = perceivers(&self.scene);
        let targets = reference_targets(&self.scene);
        let w = &self.scene.world;
        let body = |p: u32| {
            let lineage: BTreeSet<u32> = w.self_and_ancestors(p).collect();
            let mut ids = targets.iter().map(|t| t.id);
            ids.find(|t| lineage.contains(t)).unwrap_or(p)
        };
        let physics = Some(&self.physics);
        let seen = sight::look_at(&self.scene, physics, &ids, &mut self.rays, &targets, body);
        for (id, visible) in ids.into_iter().zip(seen) {
            let mut c = self.scene.world.ai_perception_mut(id).expect("perceiver");
            settle(&mut c, &visible, DT);
        }
    }

    /// Take the pending updates.
    pub fn updates(&mut self) -> Vec<(u32, PerceptionUpdate)> {
        drain_updates(&mut self.scene)
    }

    /// `id`'s memory, cloned.
    pub fn memory(&self, id: u32) -> Memory {
        let p = self.scene.world.ai_perception(id).expect("a perceiver");
        p.memory.clone()
    }

    /// Whether `id` sees `target` now.
    pub fn sees(&self, id: u32, target: u32) -> bool {
        let p = self.scene.world.ai_perception(id).expect("a perceiver");
        p.memory.in_sight.contains(&target)
    }

    pub fn put(&mut self, id: u32, at: Vec3) {
        self.scene.world.transform_mut(id).expect("alive").position = at;
        self.physics.step(&mut self.scene, DT);
    }
}

/// A perceiver standing at `at`, facing +Z, looking for the [`PLAYER`] layer.
pub fn perceiver(scene: &mut Scene, at: Vec3) -> u32 {
    let id = scene.add_entity("bot".to_string());
    scene.world.transform_mut(id).expect("new").position = at;
    let p = AIPerceptionComponent {
        sight_mask: 1 << PLAYER,
        ..Default::default()
    };
    scene.world.set_ai_perception(id, Some(p));
    id
}

pub fn target(scene: &mut Scene, at: Vec3) -> u32 {
    let id = scene.add_entity("player".to_string());
    scene.world.transform_mut(id).expect("new").position = at + Vec3::Y * 0.9;
    scene.world.set_layer(id, PLAYER);
    let mut col = ColliderComponent::from_mesh_bounds(false, Vec3::ZERO, Vec3::ZERO);
    col.shape = ColliderShape::Box {
        size: Vec3::new(0.5, 1.8, 0.5),
    };
    scene.world.set_collider(id, Some(col));
    id
}

#[cfg(test)]
pub fn noise(scene: &mut Scene, point: Vec3, loudness: f32, instigator: Option<u32>) -> usize {
    let noise = super::Noise {
        point,
        loudness,
        instigator,
        tag: "gunshot".to_string(),
    };
    super::report_noise(scene, &mut super::Noises::default(), noise)
}

/// A 3 m high static wall over `x0..x1` × `z0..z1`.
pub fn wall(scene: &mut Scene, (x0, x1): (f32, f32), (z0, z1): (f32, f32)) -> u32 {
    add_box(scene, Vec3::new(x0, 0.0, z0), Vec3::new(x1, 3.0, z1))
}

/// The target list before the prefilter, kept verbatim as the reference: every
/// active, non-static Collider or CharacterController not under another one.
fn reference_targets(scene: &Scene) -> Vec<Target> {
    let w = &scene.world;
    let mut ids: Vec<u32> = w.ids_with_collider();
    ids.extend(w.ids_with_character_controller());
    ids.sort_unstable();
    ids.dedup();
    ids.retain(|&id| w.is_active_in_hierarchy(id) && !w.is_static(id));
    let bodies: BTreeSet<u32> = ids.iter().copied().collect();
    let under = |id: u32| {
        w.self_and_ancestors(id)
            .skip(1)
            .any(|a| bodies.contains(&a))
    };
    ids.into_iter()
        .filter(|&id| !under(id))
        .map(|id| Target::of(scene, id))
        .collect()
}
