//! A floating-origin shift of the scene: every root moves by a whole number of
//! `ORIGIN_STEP`s (a power of two, so a far coordinate loses no bit), and with it each
//! store the scene keeps in world space. A shift is a pose cut (`World::cut_pose`): the
//! renderer draws it where it lands, physics warps its bodies, and no velocity changes.
//! Baked data in authored space is not rewritten; its readers add the offset.

use std::collections::BTreeSet;

use glam::{IVec3, Mat4, Vec3};

use crate::Scene;

impl Scene {
    /// Shifts the World by `steps`; returns what every position moved by.
    pub fn shift_origin(&mut self, steps: IVec3) -> Vec3 {
        let was = self.loaded.origin.offset();
        let by = self.loaded.origin.shift(steps);
        if by == Vec3::ZERO {
            return by;
        }
        let now = self.loaded.origin.offset();
        let roots: Vec<u32> = (self.world.ids().iter().copied())
            .filter(|&id| self.world.parent_id(id).is_none())
            .collect();
        let mut moved = Vec::with_capacity(roots.len());
        for &id in &roots {
            if let Some(mut t) = self.world.transform_mut(id) {
                let authored = self.loaded.prints.authored(id, t.position, was);
                t.position += by;
                moved.push((id, authored, t.position));
            }
            self.world.cut_pose(id);
        }
        moved.sort_unstable_by_key(|m| m.0);
        self.loaded.prints.rebuild(moved, now);
        self.shift_components(by, None);
        self.decals.shift_origin(by);
        self.debug_lines.shift_origin(by);
        by
    }

    pub fn authored_placement(&self, id: u32) -> Mat4 {
        let (world, loaded) = (&self.world, &self.loaded);
        if loaded.origin.is_zero() && loaded.prints.is_empty() {
            return world.local_to_world(id);
        }
        let offset = loaded.origin.offset();
        world.local_to_world_root_placed(id, |root, at| loaded.prints.authored(root, at, offset))
    }

    /// Roots that joined in authored space (an `"Additive"` load) move into the World's,
    /// with their world-space data.
    pub fn join_shifted(&mut self, roots: &[u32]) {
        if self.loaded.origin.is_zero() {
            return;
        }
        let by = -self.loaded.origin.offset_f32();
        let offset = self.loaded.origin.offset();
        for &id in roots {
            if let Some(mut t) = self.world.transform_mut(id) {
                let authored = t.position;
                t.position += by;
                self.loaded.prints.keep(id, authored, t.position, offset);
            }
            self.world.cut_pose(id);
        }
        let roots: BTreeSet<u32> = roots.iter().copied().collect();
        let w = &self.world;
        let joined = |id: u32| {
            std::iter::once(id)
                .chain(w.ancestors(id))
                .any(|a| roots.contains(&a))
        };
        let joined: BTreeSet<u32> = w.ids().iter().copied().filter(|&id| joined(id)).collect();
        self.shift_components(by, Some(&joined));
    }

    fn shift_components(&mut self, by: Vec3, only: Option<&BTreeSet<u32>>) {
        let w = &mut self.world;
        let picked = |id: &u32| only.is_none_or(|o| o.contains(id));
        macro_rules! each {
            ($ids:ident, $get:ident, $get_mut:ident $(, $when:expr)?) => {
                for id in w.$ids().into_iter().filter(picked) {
                    $(if !w.$get(id).is_some_and($when) { continue; })?
                    if let Some(mut c) = w.$get_mut(id) {
                        c.shift_origin(by);
                    }
                }
            };
        }
        each!(ids_with_nav_agent, nav_agent, nav_agent_mut);
        each!(ids_with_nav_obstacle, nav_obstacle, nav_obstacle_mut, |o| o
            .last_position
            .is_some());
        each!(ids_with_trail, trail, trail_mut, |t| !t
            .runtime
            .points
            .is_empty());
        each!(ids_with_line, line, line_mut, |l| l.use_world_space);
        each!(ids_with_animator, animator, animator_mut, |a| a
            .ik
            .iter()
            .any(|c| c.target.is_some() || c.hint.is_some()));
        each!(ids_with_particles, particles, particles_mut);
        each!(
            ids_with_ai_perception,
            ai_perception,
            ai_perception_mut,
            |p| !p.memory.is_empty()
        );
    }
}

#[cfg(test)]
#[path = "shift_tests.rs"]
mod shift_tests;
