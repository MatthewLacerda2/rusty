use glam::Vec3;

use super::{triangles, Solid};
use crate::lightmap::Rays;

/// The surfaces of some solids, for a ray to meet.
pub struct Walls(Rays);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Met {
    /// From the ray's origin, in lengths of its direction.
    pub far: f32,
    /// Its place among the solids.
    pub solid: usize,
    /// Of the side met.
    pub normal: Vec3,
}

impl Walls {
    pub fn of(solids: &[Solid]) -> Self {
        Self(Rays::build(triangles(solids)))
    }

    pub fn first(&self, from: Vec3, way: Vec3, most: f32) -> Option<Met> {
        let hit = self.0.closest(from, way, 0.0, most)?;
        let tri = &self.0.tris[hit.tri];
        let normal = tri.normal().normalize_or_zero();
        Some(Met {
            far: hit.t,
            solid: tri.mesh as usize,
            normal: if normal.dot(way) > 0.0 {
                -normal
            } else {
                normal
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ray_meets_the_nearest_solid_on_the_side_it_comes_from() {
        let wall = |x: f32| Solid::cuboid(Vec3::new(x, 0.0, 0.0), Vec3::new(x + 1.0, 4.0, 4.0));
        let walls = Walls::of(&[wall(6.0), wall(3.0)]);
        let from = |x: f32| Vec3::new(x, 1.3, 2.1);
        let met = walls
            .first(from(0.0), Vec3::X, 100.0)
            .expect("the near one");
        assert_eq!((met.solid, met.normal), (1, -Vec3::X));
        assert!((met.far - 3.0).abs() < 1e-5, "{met:?}");
        let inside = walls
            .first(from(3.5), Vec3::X, 100.0)
            .expect("its far side");
        assert_eq!((inside.solid, inside.normal), (1, -Vec3::X));
        assert_eq!(walls.first(from(0.0), Vec3::X, 2.0), None);
        assert_eq!(walls.first(from(0.0), -Vec3::X, 100.0), None);
        assert_eq!(Walls::of(&[]).first(from(0.0), Vec3::X, 100.0), None);
    }
}
