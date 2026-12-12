//! Off-mesh links on the polygons: each end lands on the polygon under the link's end point, found
//! anew whenever the polygons or the links change.

use glam::Vec3;

use super::PolyRef;
use crate::{in_mask, NavigationGraph, OffMeshLinkData};

/// `(from, link id, forward, to)`, sorted: every way a link leaves a polygon.
#[derive(Default)]
pub(crate) struct PolyLinks(Vec<(PolyRef, u32, bool, PolyRef)>);

pub(crate) struct LinkMove {
    pub to: PolyRef,
    /// Where the link leaves and lands.
    pub start: Vec3,
    pub end: Vec3,
    /// Metres, area cost weighed in.
    pub cost: f32,
    pub area: u8,
    pub data: OffMeshLinkData,
}

/// Never the link id.
type LinkWay = (PolyRef, PolyRef, bool, bool, [u32; 8]);

impl NavigationGraph {
    pub(crate) fn link_ways(&self) -> std::collections::BTreeSet<LinkWay> {
        let links: Vec<&crate::OffMeshLink> = self.offmesh_links().collect();
        let bits = |l: &crate::OffMeshLink| {
            let (s, e) = (l.start.to_array(), l.end.to_array());
            let f = [s[0], s[1], s[2], e[0], e[1], e[2], l.cost_override];
            let mut out = [u32::from(l.area); 8];
            for (o, v) in out.iter_mut().zip(f) {
                *o = v.to_bits();
            }
            out
        };
        let ways = self.poly_links.0.iter();
        ways.filter_map(|&(from, id, forward, to)| {
            let l = links.get(id as usize)?;
            Some((from, to, forward, l.bidirectional, bits(l)))
        })
        .collect()
    }

    pub(crate) fn index_poly_links(&mut self) {
        let mut out = Vec::new();
        for (id, l) in self.offmesh_links().enumerate() {
            let (Some(a), Some(b)) = (self.poly_under(l.start), self.poly_under(l.end)) else {
                continue;
            };
            out.push((a, id as u32, true, b));
            if l.bidirectional {
                out.push((b, id as u32, false, a));
            }
        }
        out.sort_unstable_by_key(|x| (x.0, x.1, x.2));
        self.poly_links = PolyLinks(out);
    }

    /// The link moves out of `here`, in a fixed order. A move costs at least the distance it
    /// covers, so A\*'s heuristic stays admissible.
    pub(crate) fn poly_link_moves(&self, here: PolyRef) -> impl Iterator<Item = LinkMove> + '_ {
        let all = &self.poly_links.0;
        let first = all.partition_point(|e| e.0 < here);
        all[first..]
            .iter()
            .take_while(move |e| e.0 == here)
            .map(move |&(_, id, forward, to)| {
                let link = self.offmesh.get(id);
                let data = link.data(forward);
                let length = data.start.distance(data.end);
                let cost = match link.cost_override >= 0.0 {
                    true => link.cost_override,
                    false => length * self.area_cost(link.area),
                };
                LinkMove {
                    to,
                    start: data.start,
                    end: data.end,
                    cost: cost.max(super::flat(data.start, data.end)),
                    area: link.area,
                    data,
                }
            })
    }

    /// The link from `a` to `b` an agent of `mask` may take that is cheapest on the way from
    /// `at` to `then`.
    pub(crate) fn poly_link_between(
        &self,
        (a, b): (PolyRef, PolyRef),
        mask: u32,
        (at, then): (Vec3, Vec3),
    ) -> Option<LinkMove> {
        let lands = in_mask(mask, self.poly_area(b));
        let way = |m: &LinkMove| at.distance(m.start) + m.cost + m.end.distance(then);
        let moves = self.poly_link_moves(a);
        let mut best: Option<(f32, LinkMove)> = None;
        for m in moves.filter(|m| m.to == b && in_mask(mask, m.area) && lands) {
            let w = way(&m);
            if best.as_ref().is_none_or(|(bw, _)| w < *bw) {
                best = Some((w, m));
            }
        }
        best.map(|(_, m)| m)
    }
}
