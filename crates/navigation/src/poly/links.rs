//! Off-mesh links on the polygons: each end lands on the polygon under its end point, found anew
//! on every polygon or link change.

use glam::Vec3;

use super::PolyRef;
use crate::{in_mask, NavigationGraph, OffMeshLinkData};

/// `(from, link id, forward, to)`, sorted; and each way with its link's indexed fields.
#[derive(Default)]
pub(crate) struct PolyLinks(Vec<(PolyRef, u32, bool, PolyRef)>, LinkWays);

impl PolyLinks {
    pub(crate) fn heap_bytes(&self) -> usize {
        let moves = self.0.capacity() * std::mem::size_of::<(PolyRef, u32, bool, PolyRef)>();
        moves + self.1.len() * std::mem::size_of::<LinkWay>()
    }
}

pub(crate) struct LinkMove {
    pub to: PolyRef,
    /// Its two ends.
    pub start: Vec3,
    pub end: Vec3,
    /// Metres, area cost weighed in.
    pub cost: f32,
    pub area: u8,
    pub data: OffMeshLinkData,
}

/// Never the link id.
type LinkWay = (PolyRef, PolyRef, bool, bool, [u32; 8]);
pub(crate) type LinkWays = std::collections::BTreeSet<LinkWay>;

fn link_bits(l: &crate::OffMeshLink) -> [u32; 8] {
    let (s, e) = (l.start.to_array(), l.end.to_array());
    let f = [s[0], s[1], s[2], e[0], e[1], e[2], l.cost_override];
    let mut out = [u32::from(l.area); 8];
    for (o, v) in out.iter_mut().zip(f) {
        *o = v.to_bits();
    }
    out
}

impl NavigationGraph {
    /// As last indexed, not from the links now held.
    pub(crate) fn link_ways(&self) -> &LinkWays {
        &self.poly_links.1
    }

    pub(crate) fn index_poly_links(&mut self) {
        let (mut out, mut ways) = (Vec::new(), LinkWays::new());
        for (id, l) in self.offmesh_links().enumerate() {
            let (Some(a), Some(b)) = (self.poly_under(l.start), self.poly_under(l.end)) else {
                continue;
            };
            let bits = link_bits(l);
            out.push((a, id as u32, true, b));
            ways.insert((a, b, true, l.bidirectional, bits));
            if l.bidirectional {
                out.push((b, id as u32, false, a));
                ways.insert((b, a, false, true, bits));
            }
        }
        out.sort_unstable_by_key(|x| (x.0, x.1, x.2));
        self.poly_links = PolyLinks(out, ways);
    }

    pub(crate) fn link_steps(&self) -> impl Iterator<Item = (PolyRef, PolyRef)> + '_ {
        self.poly_links.0.iter().map(|&(from, _, _, to)| (from, to))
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

    /// The cheapest link from `a` to `b` open to `mask`, on the way from `at` to `then`.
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
