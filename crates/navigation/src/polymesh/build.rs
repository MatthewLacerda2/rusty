//! A tile's polygons read its spans and the corners its four neighbours put on their borders.

use std::collections::{BTreeMap, BTreeSet};

use super::compact::{Compact, DX, DZ};
use super::contour::{walk_all, EDGE};
use super::detail::{detail, edge_points, strictly_inside, Sample};
use super::merge::{connect, merge};
use super::regions::monotone;
use super::seams::{stitch, Contour};
use super::simplify::simplify;
use super::triangulate::triangulate;
use super::{
    tree, DetailVert, PolyDetail, PolyVert, TilePolyMesh, DETAIL_MAX_ERROR_CELLS, MAX_EDGE_ERROR,
};
use crate::bake::CellRect;
use crate::{NavigationGraph, SpanGrid, TileKey};

const MAX_POLYS: usize = 0x7fff;
const MAX_VERTS: usize = 0xfffe;

/// A tile's region of each span: a polygon's detail samples only its own region's.
pub(super) type Regions = BTreeMap<u32, u32>;

fn outline(g: &SpanGrid, key: TileKey) -> (Vec<Contour>, Regions) {
    let compact = Compact::new(g, key);
    let (reg, _) = monotone(&compact);
    let regions = (compact.spans.iter().zip(&reg)).map(|(s, &r)| (s.span.index, r));
    let regions = regions.collect();
    let mut area = BTreeMap::new();
    for (i, &r) in reg.iter().enumerate() {
        area.entry(r).or_insert(compact.spans[i].area);
    }
    let walked = walk_all(g, &compact, &reg);
    let contours = walked
        .into_iter()
        .map(|(region, raw)| Contour {
            area: area.get(&region).copied().unwrap_or(0),
            region,
            verts: simplify(&raw, MAX_EDGE_ERROR),
        })
        .filter(|c| c.verts.len() >= 3)
        .collect();
    (contours, regions)
}

impl NavigationGraph {
    /// The cells a change over `r` rebuilds: the tiles it touches and their ring.
    pub fn polygon_rect(&self, r: CellRect) -> CellRect {
        let (lo, hi) = (self.tiles.key_of(r.x0, r.z0), self.tiles.key_of(r.x1, r.z1));
        let lo = self.tiles.span((lo.0 - 1, lo.1 - 1));
        let hi = self.tiles.span((hi.0 + 1, hi.1 + 1));
        let all = lo.union(hi);
        all.clamped(self).unwrap_or(r)
    }

    /// A tile whose polygons come out the same is not logged: a search there carries on.
    pub(crate) fn install_meshes(&mut self, meshes: BTreeMap<TileKey, Option<TilePolyMesh>>) {
        let mut changed = Vec::new();
        for (k, mesh) in meshes {
            let same = match mesh {
                Some(m) => self.polygons.insert(k, m.clone()).as_ref() == Some(&m),
                None => self.polygons.remove(&k).is_none(),
            };
            if !same {
                changed.push(k);
            }
        }
        if !changed.is_empty() {
            self.polygons_changed(Some(changed));
        }
    }
}

impl SpanGrid {
    /// `None` for a tile with no walkable span.
    pub(crate) fn tile_meshes(
        &self,
        keys: &BTreeSet<TileKey>,
    ) -> BTreeMap<TileKey, Option<TilePolyMesh>> {
        let next = |k: TileKey, d: usize| (k.0 + DX[d], k.1 + DZ[d]);
        let mut need = keys.clone();
        for &k in keys {
            need.extend((0..4).map(|d| next(k, d)));
        }
        let outlined: BTreeMap<TileKey, (Vec<Contour>, Regions)> = need
            .into_iter()
            .filter(|&k| self.tiles.tile(k).is_some())
            .map(|k| (k, outline(self, k)))
            .collect();
        let mut out = BTreeMap::new();
        for &k in keys {
            let mesh = outlined.get(&k).map(|own| {
                let around = [0, 1, 2, 3].map(|d| outlined.get(&next(k, d)).map(|o| &o.0[..]));
                self.polygons_of(k, own, around)
            });
            out.insert(k, mesh);
        }
        out
    }

    fn polygons_of(
        &self,
        key: TileKey,
        (own, regions): &(Vec<Contour>, Regions),
        around: [Option<&[Contour]>; 4],
    ) -> TilePolyMesh {
        let side = self.tiles.side;
        let mut contours = own.to_vec();
        stitch(&mut contours, side, around, 0.5 * self.agent_height);
        let mut m = TilePolyMesh::empty(key, side, self.grid_spacing);
        let mut index: BTreeMap<(i32, i32, u32), u16> = BTreeMap::new();
        let mut portals = BTreeMap::new();
        let mut polys: Vec<(Vec<u16>, u8)> = Vec::new();
        let mut of_region = Vec::new();
        for c in &contours {
            if m.verts.len() + c.verts.len() > MAX_VERTS || polys.len() + c.verts.len() > MAX_POLYS
            {
                break;
            }
            let ids = vertex_ids(&mut m, &mut index, c);
            let n = ids.len();
            for i in 0..n {
                if let Some(side) = c.verts[i].nei.checked_sub(EDGE) {
                    let (a, b) = (ids[i], ids[(i + 1) % n]);
                    portals.insert((a.min(b), a.max(b)), side as u16);
                }
            }
            let corners: Vec<(i32, i32)> = c.verts.iter().map(|v| (v.x, v.z)).collect();
            let tris: Vec<[u16; 3]> = triangulate(&corners)
                .into_iter()
                .map(|t| t.map(|i| ids[i]))
                .collect();
            let at = |v: u16| {
                (
                    i32::from(m.verts[v as usize].x),
                    i32::from(m.verts[v as usize].z),
                )
            };
            for p in merge(&tris, &at) {
                polys.push((p, c.area));
                of_region.push(c.region);
            }
        }
        m.polys = connect(&polys, &portals);
        self.add_detail(&mut m, key, (&of_region, regions));
        m.heights = self.height_cells(&m, key, (&of_region, regions));
        m.tree = tree::build(&m);
        m
    }

    fn add_detail(&self, m: &mut TilePolyMesh, key: TileKey, (of, regions): (&[u32], &Regions)) {
        let tol = DETAIL_MAX_ERROR_CELLS * self.grid_spacing;
        let reach = 0.5 * self.agent_height;
        let corner = m.corner;
        for (poly, &region) in m.polys.iter().zip(of) {
            let own = |index: usize| regions.get(&(index as u32)).is_none_or(|&r| r == region);
            let height_at =
                |x: f32, z: f32, near: f32| self.height_near(corner, (x, z), near, (reach, &own));
            let corners: Vec<PolyVert> = poly
                .vertices()
                .iter()
                .map(|&v| m.verts[v as usize])
                .collect();
            let n = corners.len();
            let edges: Vec<DetailVert> = (0..n)
                .flat_map(|i| edge_points(corners[i], corners[(i + 1) % n], &height_at, tol))
                .collect();
            let inside = self.candidates(key, &corners, region, regions);
            let (extra, tris) = detail(&corners, &edges, &inside, (tol, f32::INFINITY));
            m.detail.push(PolyDetail {
                vert_base: m.detail_verts.len() as u32,
                vert_count: extra.len() as u8,
                tri_base: m.detail_tris.len() as u32,
                tri_count: tris.len() as u8,
            });
            m.detail_verts.extend(extra);
            m.detail_tris.extend(tris);
        }
    }

    /// The highest surface at a lattice point, of the spans `own` keeps within `reach` of `near`.
    fn height_near(
        &self,
        corner: (i32, i32),
        (x, z): (f32, f32),
        near: f32,
        (reach, own): (f32, &dyn Fn(usize) -> bool),
    ) -> Option<f32> {
        let (hx, hz) = (corner.0 as f32 + x, corner.1 as f32 + z);
        let cells = |h: f32| ((h - 1.0) * 0.5).ceil() as i32..=((h + 1.0) * 0.5).floor() as i32;
        let half = 0.5 * self.grid_spacing;
        let (wx, wz) = (hx * half, hz * half);
        let mut best: Option<f32> = None;
        for cz in cells(hz) {
            for cx in cells(hx) {
                let (gx, gz) = (cx - self.tiles.origin.0, cz - self.tiles.origin.1);
                for index in self.span_range(gx, gz) {
                    let s = crate::SpanRef {
                        gx,
                        gz,
                        index: index as u32,
                    };
                    let y = self.surface_y(s, wx, wz);
                    let walkable = self.spans[index].area != crate::NOT_WALKABLE_AREA && own(index);
                    if walkable && (y - near).abs() <= reach && best.is_none_or(|b| y > b) {
                        best = Some(y);
                    }
                }
            }
        }
        best
    }

    fn candidates(
        &self,
        key: TileKey,
        corners: &[PolyVert],
        region: u32,
        regions: &Regions,
    ) -> Vec<Sample> {
        let (lo, hi) = corners
            .iter()
            .fold(((u16::MAX, u16::MAX), (0, 0)), |(lo, hi), v| {
                (
                    (lo.0.min(v.x), lo.1.min(v.z)),
                    (hi.0.max(v.x), hi.1.max(v.z)),
                )
            });
        let side = self.tiles.side;
        let origin = (
            key.0 * side - self.tiles.origin.0,
            key.1 * side - self.tiles.origin.1,
        );
        let cells = |a: u16, b: u16| i32::from(a) / 2..(i32::from(b) / 2).min(side);
        let mut out = Vec::new();
        for lz in cells(lo.1, hi.1) {
            for lx in cells(lo.0, hi.0) {
                let (x, z) = (2 * lx + 1, 2 * lz + 1);
                if !strictly_inside(corners, x, z) {
                    continue;
                }
                let (gx, gz) = (origin.0 + lx, origin.1 + lz);
                let w = self.cell_center(gx, gz);
                for index in self.span_range(gx, gz) {
                    let s = crate::SpanRef {
                        gx,
                        gz,
                        index: index as u32,
                    };
                    if regions.get(&(index as u32)) == Some(&region) {
                        out.push(Sample {
                            x,
                            z,
                            y: self.surface_y(s, w.x, w.z),
                        });
                    }
                }
            }
        }
        out
    }
}

/// The contour's corners as the tile's vertex indices, a corner two contours share named once.
fn vertex_ids(
    m: &mut TilePolyMesh,
    index: &mut BTreeMap<(i32, i32, u32), u16>,
    c: &Contour,
) -> Vec<u16> {
    let lattice = |c: i32| (2 * c) as u16;
    c.verts
        .iter()
        .map(|v| {
            *index.entry((v.x, v.z, v.y.to_bits())).or_insert_with(|| {
                m.verts.push(PolyVert {
                    x: lattice(v.x),
                    z: lattice(v.z),
                    y: v.y,
                });
                (m.verts.len() - 1) as u16
            })
        })
        .collect()
}
