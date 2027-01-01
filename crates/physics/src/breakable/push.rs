use glam::Vec3;

use super::{breakable_above, centre, pieces_of, Motion};
use crate::world::PhysicsWorld;
use crate::writes::Frozen;
use rusty_scene::Scene;

/// What `impulse` at `point` adds to `id`'s linear and angular velocity; `None` when it is no
/// dynamic body.
pub fn velocity_change(
    scene: &Scene,
    physics: Option<&PhysicsWorld>,
    id: u32,
    (impulse, point): (Vec3, Vec3),
) -> Option<(Vec3, Vec3)> {
    let (mass, frozen) = {
        let rb = scene.world.rigidbody(id).filter(|rb| !rb.is_kinematic)?;
        (rb.mass.max(0.0001), Frozen::of(Some(&rb)))
    };
    let response = physics.and_then(|p| p.impulse_response(id, (impulse, point), frozen));
    // Without a live body (outside Play) only the linear part applies; 0.0001 kg floors the mass.
    Some(response.unwrap_or((frozen.linear(impulse / mass), Vec3::ZERO)))
}

/// A hit's push on a whole, read before its scripts answer: one that breaks it itself leaves no
/// body to push.
pub struct PushAhead {
    whole: u32,
    body: u32,
    pieces: Vec<u32>,
    motion: Motion,
}

impl PushAhead {
    /// `None` when the push would not move the whole `struck` is part of.
    pub fn read(
        scene: &Scene,
        physics: Option<&PhysicsWorld>,
        struck: u32,
        push: (Vec3, Vec3),
    ) -> Option<Self> {
        let w = &scene.world;
        let whole = breakable_above(w, struck)?;
        let body = w.body_carrier(whole)?;
        if w.body_carrier(struck) != Some(body) || w.is_static(body) {
            return None;
        }
        let (lin, ang) = velocity_change(scene, physics, body, push)?;
        let com = physics.and_then(|p| p.centre_of_mass(body));
        Some(Self {
            whole,
            body,
            pieces: pieces_of(w, whole),
            motion: Motion {
                lin,
                ang,
                com: com.unwrap_or_else(|| centre(w, body)),
            },
        })
    }

    /// Gives it to the pieces if the whole broke since. Whether the body it was for went with it.
    pub fn follow(&self, scene: &mut Scene) -> bool {
        let w = &mut scene.world;
        if !w.breakable(self.whole).is_some_and(|b| b.broken) {
            return false;
        }
        for &piece in &self.pieces {
            let at = centre(w, piece);
            if let Some(mut rb) = w.rigidbody_mut(piece) {
                rb.velocity += self.motion.at(at);
                rb.angular_velocity += self.motion.ang;
            }
        }
        self.body == self.whole
    }
}
