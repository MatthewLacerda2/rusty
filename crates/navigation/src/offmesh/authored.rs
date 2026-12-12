//! A link end snaps to the walkable point nearest it within [`LINK_SNAP_DISTANCE`] (Unity connects
//! a link end to the navmesh near it); a link with an end that finds none connects nothing until
//! the navmesh or the link moves.

use glam::Vec3;

use super::super::{NavigationGraph, SpanRef};
use super::{OffMeshLink, OffMeshLinkKind};
use rusty_components::LINK_SNAP_DISTANCE;
use rusty_scene::Scene;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AuthoredKey {
    pub start: Vec3,
    pub end: Vec3,
    pub bidirectional: bool,
    pub cost_override: f32,
    pub area: u8,
}

pub fn authored_keys(scene: &Scene) -> Vec<(u32, AuthoredKey)> {
    let mut out: Vec<_> = scene
        .world
        .ids_with_offmesh_link()
        .into_iter()
        .filter(|&id| scene.world.is_active_in_hierarchy(id))
        .filter_map(|id| {
            let link = scene.world.offmesh_link(id)?.clone();
            link.active.then_some(())?;
            let (start, end) = link.world_ends(scene.world.local_to_world(id));
            let key = AuthoredKey {
                start,
                end,
                bidirectional: link.bidirectional,
                cost_override: link.cost_override,
                area: link.area,
            };
            Some((id, key))
        })
        .collect();
    out.sort_by_key(|&(id, _)| id);
    out
}

impl NavigationGraph {
    pub(in super::super) fn resolve_authored(
        &self,
        keys: &[(u32, AuthoredKey)],
    ) -> Vec<OffMeshLink> {
        keys.iter()
            .filter_map(|&(id, k)| {
                let (start, from) = self.snap_link_end(k.start)?;
                let (end, to) = self.snap_link_end(k.end)?;
                Some(OffMeshLink {
                    kind: OffMeshLinkKind::Manual,
                    start,
                    end,
                    from: self.link_end(from),
                    to: self.link_end(to),
                    bidirectional: k.bidirectional,
                    cost_override: k.cost_override,
                    area: k.area,
                    owner: Some(id),
                })
            })
            .collect()
    }

    pub fn link_connected(&self, id: u32) -> bool {
        self.offmesh.authored.iter().any(|l| l.owner == Some(id))
    }

    /// On the spans, which a rebake has written before it builds the polygons; ties keep the
    /// first span in storage order.
    fn snap_link_end(&self, p: Vec3) -> Option<(Vec3, SpanRef)> {
        if !p.is_finite() {
            return None;
        }
        let rings = (LINK_SNAP_DISTANCE / self.grid_spacing).ceil() as i32;
        let (cx, cz) = self.world_to_grid(p);
        let h = self.grid_spacing * (0.5 - 1e-3);
        let mut best: Option<(f32, Vec3, SpanRef)> = None;
        for gz in cz - rings..=cz + rings {
            for gx in cx - rings..=cx + rings {
                let c = self.cell_center(gx, gz);
                for index in self.span_range(gx, gz) {
                    let s = SpanRef {
                        gx,
                        gz,
                        index: index as u32,
                    };
                    let at = Vec3::new(
                        p.x.clamp(c.x - h, c.x + h),
                        self.spans[index].y,
                        p.z.clamp(c.z - h, c.z + h),
                    );
                    let d = at.distance_squared(p);
                    if d <= LINK_SNAP_DISTANCE * LINK_SNAP_DISTANCE && best.is_none_or(|b| d < b.0)
                    {
                        best = Some((d, at, s));
                    }
                }
            }
        }
        best.map(|(_, at, s)| (at, s))
    }
}
