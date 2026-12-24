//! The ground by cell, turned and scaled as the entity is but not moved: neither a slide nor a
//! floating origin's shift moves a clump on it.

use glam::{Mat3, Vec2, Vec3};

use rusty_asset::mesh_data::Shared;
use rusty_components::mesh::Vertex;

/// Metres.
pub(super) const CELL: f32 = 8.0;
/// Cells: a larger triangle is tried by every cell, listed in none.
const WIDE: f32 = 64.0;

pub(super) type CellAt = (i32, i32);

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Corner {
    pub at: Vec3,
    /// Across the mesh's own x and z extent, 0 to 1.
    pub across: Vec2,
    pub colour: Vec3,
    pub normal: Vec3,
    pub uv: Vec2,
    pub lightmap_uv: Vec2,
}

impl Corner {
    pub(super) fn toward(self, to: Self, t: f32) -> Self {
        Self {
            at: self.at.lerp(to.at, t),
            across: self.across.lerp(to.across, t),
            colour: self.colour.lerp(to.colour, t),
            normal: self.normal.lerp(to.normal, t),
            uv: self.uv.lerp(to.uv, t),
            lightmap_uv: self.lightmap_uv.lerp(to.lightmap_uv, t),
        }
    }
}

pub(super) fn cell_of(at: f32) -> i32 {
    (at / CELL).floor() as i32
}

#[derive(Default)]
pub(super) struct Surface {
    vertices: Shared<Vertex>,
    indices: Shared<u32>,
    turned: Mat3,
    upright: Mat3,
    /// The mesh's own least x and z, and one over its size.
    across: (Vec2, Vec2),
    rows: Vec<(CellAt, u32)>,
    wide: Vec<u32>,
    pub(super) span: Option<(CellAt, CellAt)>,
}

impl Surface {
    pub(super) fn new(
        (vertices, indices): (Shared<Vertex>, Shared<u32>),
        turned: Mat3,
        max_slope: f32,
    ) -> Self {
        let mut surface = Self {
            vertices,
            indices,
            turned,
            upright: cofactor(turned),
            ..Self::default()
        };
        surface.across = surface.extent();
        let level = max_slope.to_radians().cos() - 1e-5;
        for tri in 0..(surface.indices.len() / 3) as u32 {
            surface.list(tri, level);
        }
        surface.rows.sort_unstable();
        surface
    }

    fn extent(&self) -> (Vec2, Vec2) {
        let flat = |v: &Vertex| Vec2::new(v.position[0], v.position[2]);
        let (mut low, mut high) = (Vec2::MAX, Vec2::MIN);
        for at in self.vertices.iter().map(flat) {
            (low, high) = (low.min(at), high.max(at));
        }
        (low, (high - low).max(Vec2::splat(1e-6)).recip())
    }

    fn list(&mut self, tri: u32, level: f32) {
        let Some(corners) = self.triangle(tri) else {
            return;
        };
        let [a, b, c] = corners.map(|c| c.at);
        // A mirrored ground's winding is turned over.
        let face = (b - a).cross(c - a) * self.turned.determinant().signum();
        if !face.is_finite() || face.y < level * face.length() || face == Vec3::ZERO {
            return;
        }
        let (low, high) = (a.min(b).min(c), a.max(b).max(c));
        let (first, last) = (
            (cell_of(low.x), cell_of(low.z)),
            (cell_of(high.x), cell_of(high.z)),
        );
        let (from, to) = self.span.unwrap_or((first, last));
        self.span = Some((
            (from.0.min(first.0), from.1.min(first.1)),
            (to.0.max(last.0), to.1.max(last.1)),
        ));
        let cells = |a: f32, b: f32| (b - a) / CELL + 2.0;
        if cells(low.x, high.x) * cells(low.z, high.z) > WIDE {
            self.wide.push(tri);
            return;
        }
        for x in first.0..=last.0 {
            self.rows.extend((first.1..=last.1).map(|z| ((x, z), tri)));
        }
    }

    fn triangle(&self, tri: u32) -> Option<[Corner; 3]> {
        let at = tri as usize * 3;
        let corners = self.indices.get(at..at + 3)?;
        let corner = |i: u32| {
            let v = self.vertices.get(i as usize)?;
            let own = Vec3::from_array(v.position);
            Some(Corner {
                at: self.turned * own,
                across: (Vec2::new(own.x, own.z) - self.across.0) * self.across.1,
                colour: Vec3::from(
                    [v.color[0], v.color[1], v.color[2]].map(|c| f32::from(c) / 255.0),
                ),
                normal: self.upright * Vec3::from_array(v.normal),
                uv: Vec2::from_array(v.tex_coords),
                lightmap_uv: Vec2::from_array(v.lightmap_uv),
            })
        };
        Some([
            corner(corners[0])?,
            corner(corners[1])?,
            corner(corners[2])?,
        ])
    }

    pub(super) fn triangles(&self, cell: CellAt) -> impl Iterator<Item = (u32, [Corner; 3])> + '_ {
        let from = self.rows.partition_point(|&(at, _)| at < cell);
        let listed = self.rows[from..].iter();
        let listed = listed.take_while(move |&&(at, _)| at == cell);
        let mut all: Vec<u32> = listed.map(|&(_, tri)| tri).collect();
        all.extend(&self.wide);
        all.sort_unstable();
        all.into_iter()
            .filter_map(|tri| Some((tri, self.triangle(tri)?)))
    }
}

/// The triangle's part in the cell, a convex ring. A wall along two cells' edge is one's alone.
pub(super) fn inside(triangle: [Corner; 3], (x, z): CellAt) -> Vec<Corner> {
    let low = Vec2::new(x as f32, z as f32) * CELL;
    let high = low + CELL;
    let mut ring = triangle.to_vec();
    ring = cut(&ring, |c| c.at.x - low.x);
    ring = cut(&ring, |c| high.x - c.at.x);
    ring = cut(&ring, |c| c.at.z - low.y);
    ring = cut(&ring, |c| high.y - c.at.z);
    let middle = ring.iter().map(|c| c.at).sum::<Vec3>() / ring.len().max(1) as f32;
    if middle.x >= high.x || middle.z >= high.y {
        ring.clear();
    }
    ring
}

fn cut(ring: &[Corner], depth: impl Fn(&Corner) -> f32) -> Vec<Corner> {
    let mut kept = Vec::with_capacity(ring.len() + 1);
    for (i, &here) in ring.iter().enumerate() {
        let next = ring[(i + 1) % ring.len()];
        let (d, e) = (depth(&here), depth(&next));
        if d >= 0.0 {
            kept.push(here);
        }
        if (d < 0.0) != (e < 0.0) {
            kept.push(here.toward(next, d / (d - e)));
        }
    }
    kept
}

/// Turns normals, whatever their length.
fn cofactor(m: Mat3) -> Mat3 {
    let (x, y, z) = (m.x_axis, m.y_axis, m.z_axis);
    let side = m.determinant().signum();
    Mat3::from_cols(y.cross(z), z.cross(x), x.cross(y)) * side
}
