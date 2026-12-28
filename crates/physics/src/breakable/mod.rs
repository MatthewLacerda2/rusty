//! Cuts a whole's pieces loose. Order in a tick: `docs/api/Breakable.md`.

mod impact;
mod loose;
mod push;
#[cfg(test)]
mod tests;

use glam::Vec3;

pub use loose::{age_pieces, MAX_PIECES};
pub use push::{velocity_change, PushAhead};

use crate::world::PhysicsWorld;
use rusty_components::{BreakableComponent, TransformComponent};
use rusty_ecs::World;
use rusty_scene::rehydrate::warn_once_of;
use rusty_scene::Scene;

#[derive(Debug, Clone, PartialEq)]
pub struct Broken {
    pub id: u32,
    pub point: Vec3,
    pub pieces: Vec<u32>,
}

/// About `com`.
#[derive(Debug, Clone, Copy, Default)]
struct Motion {
    lin: Vec3,
    ang: Vec3,
    com: Vec3,
}

impl Motion {
    fn at(&self, point: Vec3) -> Vec3 {
        self.lin + self.ang.cross(point - self.com)
    }
}

/// The nearest `Breakable` from `id` up.
pub fn breakable_above(world: &World, id: u32) -> Option<u32> {
    world
        .self_and_ancestors(id)
        .find(|&a| world.has_breakable(a))
}

/// `None` when it was broken already, is inactive, is being destroyed or has no pieces.
pub fn break_whole(
    scene: &mut Scene,
    physics: Option<&PhysicsWorld>,
    id: u32,
    point: Option<Vec3>,
) -> Option<Broken> {
    let motion = motion_of(scene, physics, id);
    cut(scene, id, point, motion)
}

/// Its pieces, in the order the model's file lists them.
pub fn pieces_of(world: &World, whole: u32) -> Vec<u32> {
    let mut pieces = world.children(whole);
    // lint: allow(active-self) a piece hangs switched off itself, whatever its parents are
    pieces.retain(|&p| !world.is_active_self(p) && world.has_rigidbody(p));
    pieces
}

/// Its own collider's body when no `Rigidbody` is above.
fn carrier(world: &World, id: u32) -> u32 {
    world.body_carrier(id).unwrap_or(id)
}

fn motion_of(scene: &Scene, physics: Option<&PhysicsWorld>, id: u32) -> Motion {
    let w = &scene.world;
    let body = carrier(w, id);
    if w.is_static(body) {
        return Motion::default();
    }
    let dynamic = w.rigidbody(body).filter(|rb| !rb.is_kinematic);
    let velocity = dynamic
        .map(|rb| (rb.velocity, rb.angular_velocity))
        .or_else(|| physics?.velocity_of(body));
    let Some((lin, ang)) = velocity else {
        return Motion::default();
    };
    let com = physics.and_then(|p| p.centre_of_mass(body));
    Motion {
        lin,
        ang,
        com: com.unwrap_or_else(|| centre(w, body)),
    }
}

fn centre(world: &World, id: u32) -> Vec3 {
    let bounds = world.collider_bounds(id);
    bounds.map_or_else(|| world.world_position(id), |(lo, hi)| (lo + hi) * 0.5)
}

fn cut(scene: &mut Scene, id: u32, point: Option<Vec3>, motion: Motion) -> Option<Broken> {
    let whole = scene.world.breakable(id).map(|b| b.clone())?;
    let gone = !scene.world.is_active_in_hierarchy(id) || scene.is_doomed(id);
    if whole.broken || gone {
        return None;
    }
    let pieces = pieces_of(&scene.world, id);
    if pieces.is_empty() {
        // A loose piece carries the component with nothing beneath it.
        if whole.loose.is_none() {
            warn_no_pieces(scene, id);
        }
        return None;
    }
    let boxes: Vec<(Vec3, Vec3)> = pieces
        .iter()
        .map(|&p| {
            let at = scene.world.world_position(p);
            scene.world.collider_bounds(p).unwrap_or((at, at))
        })
        .collect();
    let (lo, hi) = boxes
        .iter()
        .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(lo, hi), b| {
            (lo.min(b.0), hi.max(b.1))
        });
    let point = point.unwrap_or((lo + hi) * 0.5);
    let mass = |p: &u32| scene.world.rigidbody(*p).map_or(0.0, |rb| rb.mass);
    let mass: f32 = pieces.iter().map(mass).sum();
    let speed = whole.impulse / mass.max(MIN_MASS);
    switch_off(scene, id);
    for (&piece, (a, b)) in pieces.iter().zip(boxes) {
        let at = (a + b) * 0.5;
        let near = 1.0 - (at - point).length() / (hi - lo).length().max(f32::EPSILON);
        let away = (at - point).normalize_or_zero() * speed * near.max(0.0);
        detach(scene, piece, &whole);
        if let Some(mut rb) = scene.world.rigidbody_mut(piece) {
            rb.velocity = motion.at(at) + away;
            rb.angular_velocity = motion.ang;
        }
    }
    loose::hold_limit(scene);
    Some(Broken { id, point, pieces })
}

/// Below any piece the importer makes; keeps a hand-set zero mass finite.
const MIN_MASS: f32 = 1.0e-4;

fn warn_no_pieces(scene: &Scene, id: u32) {
    let name = scene.world.name(id).map(|n| n.clone()).unwrap_or_default();
    warn_once_of(&format!("breakable {id} {name}"), || {
        format!(
            "'{name}' (entity {id}) has a Breakable but no pieces, so it cannot break: a piece \
             is an inactive child with a Rigidbody"
        )
    });
}

/// The entity stays, for its scripts.
fn switch_off(scene: &mut Scene, id: u32) {
    let w = &mut scene.world;
    let levels: Vec<u32> = w
        .lod_group(id)
        .map(|g| g.renderers().collect())
        .unwrap_or_default();
    for level in levels {
        w.set_active(level, false);
    }
    w.set_mesh(id, None);
    if let Some(mut collider) = w.collider_mut(id) {
        collider.active = false;
    }
    w.set_joint(id, None);
    w.set_rigidbody(id, None);
    if let Some(mut b) = w.breakable_mut(id) {
        b.broken = true;
    }
}

fn detach(scene: &mut Scene, piece: u32, whole: &BreakableComponent) {
    let world = scene.world.local_to_world(piece);
    if scene.reparent(piece, None).is_err() {
        return;
    }
    let w = &mut scene.world;
    if let Some(mut t) = w.transform_mut(piece) {
        *t = TransformComponent::from_matrix(world);
    }
    if let Some(mut mesh) = w.mesh_mut(piece) {
        mesh.offset_scale = None;
    }
    // A `.prefab`'s part left its instance, which would no longer rebuild it.
    if w.prefab_link(piece).is_some_and(|l| l.local_id != 0) {
        w.take_prefab_link(piece);
    }
    let own = w.breakable(piece).map(|b| b.clone());
    let own = BreakableComponent {
        broken: false,
        lifetime: whole.lifetime,
        loose: Some(0),
        ..own.unwrap_or_else(|| whole.clone())
    };
    w.set_breakable(piece, Some(own));
    w.set_static(piece, false);
    w.set_active(piece, true);
}
