//! The solver does not own a pose along its frozen axes: there a written Transform does.

use glam::{BVec3, Vec3};
use rapier3d::prelude::*;

use super::body_to_write;
use crate::compound::world_to_local;
use crate::convert::{from_pose, to_pose};
use crate::shape::build::EntityBodyState;
use crate::world::PhysicsWorld;
use rusty_components::RigidBodyComponent;
use rusty_scene::Scene;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Frozen {
    pub position: BVec3,
    pub rotation: BVec3,
}

impl Frozen {
    pub(crate) fn of(rb: Option<&RigidBodyComponent>) -> Self {
        rb.map_or_else(Self::default, |r| Self {
            position: r.freeze_position,
            rotation: r.freeze_rotation,
        })
    }

    /// rapier's lock stops forces only: it would carry a velocity written along a frozen axis.
    pub(crate) fn velocity(self, rb: Option<&RigidBodyComponent>) -> (Vec3, Vec3) {
        let (lin, ang) = rb.map_or_else(Default::default, |r| (r.velocity, r.angular_velocity));
        (self.linear(lin), self.angular(ang))
    }

    pub(crate) fn linear(self, v: Vec3) -> Vec3 {
        Vec3::select(self.position, Vec3::ZERO, v)
    }

    pub(crate) fn angular(self, v: Vec3) -> Vec3 {
        Vec3::select(self.rotation, Vec3::ZERO, v)
    }

    pub(crate) fn held_by(self, body: &RigidBody) -> bool {
        body.locked_axes() == self.axes()
    }

    pub(crate) fn hold(self, body: &mut RigidBody) {
        body.set_locked_axes(self.axes(), true);
        // That term reads the unlocked inertia, so it would turn a body about a frozen axis.
        body.enable_gyroscopic_forces(!self.rotation.any());
    }

    fn axes(self) -> LockedAxes {
        let bits = self.position.bitmask() | self.rotation.bitmask() << 3;
        LockedAxes::from_bits_truncate(bits as u8)
    }
}

impl PhysicsWorld {
    /// Position lands along the frozen axes; rotation, whole, when any turn is frozen.
    pub(crate) fn place_frozen(
        &mut self,
        scene: &Scene,
        owner: u32,
        handle: RigidBodyHandle,
        snap: &EntityBodyState,
    ) {
        // A bone's Transform is the Animator's to write, each tick.
        if snap.frozen == Frozen::default() || scene.is_bone(owner) {
            return;
        }
        let Some(body) = self.bodies.get(handle) else {
            return;
        };
        if !body.is_dynamic() || !body.is_enabled() {
            return;
        }
        let (pos, rot) = from_pose(body.position());
        // As `write_back` left it, bit for bit: a world pose rounds under a parent.
        let left = world_to_local(scene, owner, pos, rot);
        let Some(now) = scene
            .world
            .transform(owner)
            .map(|t| (t.position, t.rotation))
        else {
            return;
        };
        let moved = now.0 != left.0 && snap.pos.is_finite();
        let turned = now.1 != left.1 && snap.frozen.rotation.any() && snap.rot.is_finite();
        let pose = to_pose(
            if moved {
                Vec3::select(snap.frozen.position, snap.pos, pos)
            } else {
                pos
            },
            if turned { snap.rot } else { rot },
        );
        let differs = |b: &RigidBody| *b.position() != pose;
        if let Some(body) = body_to_write(&mut self.bodies, handle, differs) {
            body.set_position(pose, true);
        }
    }
}
