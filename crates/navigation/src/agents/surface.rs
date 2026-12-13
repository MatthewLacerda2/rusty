//! Detour's `moveAlongSurface`: an agent moves over the polygons and slides along a wall that
//! stops it; it stands on its polygon's surface.

use glam::Vec3;

use super::super::NavigationGraph;
use rusty_scene::NavMeshAgentComponent;

impl NavigationGraph {
    /// Detour's `moveAlongSurface`: velocity a wall stops is dropped.
    pub(super) fn slide(
        &self,
        agent: &mut NavMeshAgentComponent,
        body: Vec3,
        delta_time: f32,
    ) -> Vec3 {
        let current_pos = agent.feet(body);
        let Some(on) = self.poly_under(current_pos) else {
            agent.velocity = Vec3::ZERO;
            return body;
        };
        let step = Vec3::new(agent.velocity.x, 0.0, agent.velocity.z) * delta_time;
        let (mut final_pos, on) = self.move_along_surface(on, current_pos, step);
        if delta_time > 0.0 {
            let moved = (final_pos - current_pos) / delta_time;
            agent.velocity = Vec3::new(moved.x, 0.0, moved.z);
        }
        final_pos.y = self.stand_height(on, final_pos);
        agent.body(final_pos)
    }
}

impl NavigationGraph {
    /// A move a wall stops slides on along that wall, once.
    pub(crate) fn move_along_surface(
        &self,
        on: crate::PolyRef,
        from: Vec3,
        step: Vec3,
    ) -> (Vec3, crate::PolyRef) {
        let target = from + step;
        let from = self.inside(on, from);
        let (walk, wall) = self.walk(on, (from, target), |_| true);
        let at = Vec3::new(walk.position.x, from.y, walk.position.z);
        let (Some((a, b)), true) = (wall, walk.hit) else {
            return (at, walk.poly);
        };
        let along = Vec3::new(b.x - a.x, 0.0, b.z - a.z).normalize_or_zero();
        let at = self.inside(walk.poly, at);
        let slid = self
            .walk(walk.poly, (at, at + along * along.dot(target - at)), |_| {
                true
            })
            .0;
        (
            Vec3::new(slid.position.x, from.y, slid.position.z),
            slid.poly,
        )
    }

    /// A millimetre into polygon `r` from its point nearest `p`: a walk from it never starts
    /// outside on rounding.
    fn inside(&self, r: crate::PolyRef, p: Vec3) -> Vec3 {
        let q = self.closest_on(r, p);
        let towards = (self.corners(r).centre() - q) * Vec3::new(1.0, 0.0, 1.0);
        Vec3::new(q.x, p.y, q.z) + towards.normalize_or_zero() * 1e-3
    }

    /// On the polygon's height cells where it keeps them (`polymesh::heights`).
    fn stand_height(&self, on: crate::PolyRef, p: Vec3) -> f32 {
        match self.polygons.get(&on.tile) {
            Some(m) if (on.poly as usize) < m.polys.len() => {
                m.stand_height(on.poly as usize, p, self.tiles.side)
            }
            _ => p.y,
        }
    }
}
