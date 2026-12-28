use std::collections::BTreeMap;

use glam::Vec3;

use super::{breakable_above, carrier, cut, Broken, Motion};
use crate::events::collision::{CollisionEvents, VelocitySnapshot};
use crate::world::PhysicsWorld;
use rusty_scene::Scene;

impl PhysicsWorld {
    pub(super) fn centre_of_mass(&self, id: u32) -> Option<Vec3> {
        let body = self.bodies.get(*self.id_to_body.get(&id)?)?;
        Some(body.center_of_mass())
    }

    pub(super) fn velocity_of(&self, id: u32) -> Option<(Vec3, Vec3)> {
        let body = self.bodies.get(*self.id_to_body.get(&id)?)?;
        Some((body.linvel(), body.angvel()))
    }

    /// Each whole at its tick's hardest contact, with the velocity it had before the solve.
    pub(crate) fn break_on_impact(
        &self,
        scene: &mut Scene,
        collisions: &CollisionEvents,
        before: &VelocitySnapshot,
    ) -> Vec<Broken> {
        let w = &scene.world;
        let threshold = |id: u32| {
            let b = w.breakable(id).filter(|b| !b.broken)?;
            (b.impact_threshold > 0.0).then_some((id, b.impact_threshold))
        };
        let ids = w.ids_with_breakable().into_iter();
        let armed: BTreeMap<u32, f32> = ids.filter_map(threshold).collect();
        if armed.is_empty() {
            return Vec::new();
        }
        let mut hits: BTreeMap<u32, (f32, Vec3)> = BTreeMap::new();
        for pair in &collisions.stayed {
            for (id, _, contact) in pair.sides() {
                let Some(whole) = breakable_above(&scene.world, id) else {
                    continue;
                };
                let breaks = armed.get(&whole).is_some_and(|&t| contact.impulse >= t);
                let harder = hits.get(&whole).is_none_or(|h| contact.impulse > h.0);
                if breaks && harder {
                    hits.insert(whole, (contact.impulse, contact.point));
                }
            }
        }
        let cut_one = |(whole, (_, point)): (u32, (f32, Vec3))| {
            let motion = self.motion_before(scene, whole, before);
            cut(scene, whole, Some(point), motion)
        };
        hits.into_iter().filter_map(cut_one).collect()
    }

    fn motion_before(&self, scene: &Scene, whole: u32, before: &VelocitySnapshot) -> Motion {
        let body = carrier(&scene.world, whole);
        let handle = self.id_to_body.get(&body);
        // A kinematic body's rapier velocity is its scripted move, which its pieces keep too.
        let was = handle.and_then(|h| before.get(h));
        was.map_or_else(Motion::default, |v| Motion {
            lin: v.lin,
            ang: v.ang,
            // Where the step left it, as the pieces are.
            com: self.centre_of_mass(body).unwrap_or_default(),
        })
    }
}
