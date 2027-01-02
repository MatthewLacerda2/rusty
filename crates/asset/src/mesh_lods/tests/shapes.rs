//! Welded grids: vertices are shared within a face and apart across a hard edge or a UV seam.

use glam::{Vec2, Vec3};

use crate::mesh_data::{SubMesh, Vertex};

#[derive(Default)]
pub struct Shape {
    vertices: Vec<Vertex>,
    indices: Vec<u32>,
}

impl Shape {
    /// `across` by `down` quads, each vertex from its place in the unit square.
    pub fn grid(
        mut self,
        (across, down): (u32, u32),
        vertex: impl Fn(Vec2) -> (Vec3, Vec3, Vec2),
    ) -> Self {
        let base = self.vertices.len() as u32;
        for i in 0..(across + 1) * (down + 1) {
            let (x, y) = (i % (across + 1), i / (across + 1));
            let at = Vec2::new(x as f32 / across as f32, y as f32 / down as f32);
            let (position, normal, uv) = vertex(at);
            (self.vertices).push(Vertex::new(position, normal, uv.to_array()));
        }
        for q in 0..across * down {
            let a = base + q / across * (across + 1) + q % across;
            let (b, c, d) = (a + 1, a + across + 2, a + across + 1);
            self.indices.extend([a, b, c, a, c, d]);
        }
        self
    }

    pub fn cube(self, at: Vec3, size: f32, cuts: u32) -> Self {
        self.boxed(at, Vec3::splat(size), cuts)
    }

    pub fn boxed(mut self, at: Vec3, size: Vec3, cuts: u32) -> Self {
        let sides = [Vec3::X, Vec3::Y, Vec3::Z, -Vec3::X, -Vec3::Y, -Vec3::Z];
        for n in sides {
            let u = Vec3::new(n.z, n.x, n.y);
            let v = n.cross(u);
            self = self.grid((cuts, cuts), |p| {
                let flat = n + u * (p.x * 2.0 - 1.0) + v * (p.y * 2.0 - 1.0);
                (at + flat * size * 0.5, n, p)
            });
        }
        self
    }

    pub fn sub_mesh(self) -> SubMesh {
        SubMesh {
            id: "Shape".into(),
            vertices: self.vertices.into(),
            indices: self.indices.into(),
            ranges: Vec::new(),
            skin: None,
            clips: Vec::new(),
            node_name: None,
            clusters: None,
            lods: None,
        }
    }
}

pub fn sphere() -> SubMesh {
    let point = |p: Vec2| {
        let (lon, lat) = (p.x * std::f32::consts::TAU, p.y * std::f32::consts::PI);
        // The seam's two columns are one place.
        let lon = if p.x == 1.0 { 0.0 } else { lon };
        let ring = if p.y == 0.0 || p.y == 1.0 {
            0.0
        } else {
            lat.sin()
        };
        let n = Vec3::new(lon.cos() * ring, -lat.cos(), -lon.sin() * ring);
        (n, n, p)
    };
    Shape::default().grid((48, 24), point).sub_mesh()
}

pub fn cube() -> SubMesh {
    Shape::default().cube(Vec3::ZERO, 2.0, 16).sub_mesh()
}

/// Two flat halves whose UVs jump where they meet, at x = 0.
pub fn seamed_plane() -> SubMesh {
    let half = |x: f32, u: f32| {
        move |p: Vec2| {
            (
                Vec3::new(x + p.x, 0.0, 1.0 - p.y),
                Vec3::Y,
                Vec2::new(u + p.x, p.y),
            )
        }
    };
    let shape = Shape::default().grid((16, 16), half(-1.0, 0.0));
    shape.grid((16, 16), half(0.0, 5.0)).sub_mesh()
}

pub const SEATS: usize = 20;

pub fn row_of_boxes() -> SubMesh {
    let boxed = |s: Shape, i: usize| s.cube(Vec3::X * i as f32, 0.5, 4);
    (0..SEATS).fold(Shape::default(), boxed).sub_mesh()
}
