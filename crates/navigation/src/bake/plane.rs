//! Two tops level within [`TOP_EPS`] meet at a crease (a ramp's upper end on the deck): the steeper
//! plane wins, because the span's top caps it where the flatter one takes over.

use glam::{Vec2, Vec3};

use super::super::Surface;

/// Metres.
pub(super) const TOP_EPS: f32 = 1e-3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Plane {
    pub y: f32,
    pub slope: Vec2,
}

#[derive(Clone, Copy)]
pub(super) struct Incline {
    from: Vec3,
    slope: Vec2,
}

impl Incline {
    pub fn at(self, centre: Vec2) -> Plane {
        let Self { from, slope } = self;
        let y = from.y + slope.dot(centre - Vec2::new(from.x, from.z));
        Plane { y, slope }
    }
}

impl Plane {
    pub fn of(t: [Vec3; 3]) -> Option<Incline> {
        let n = (t[1] - t[0]).cross(t[2] - t[0]);
        if n.y.abs() <= f32::EPSILON * n.length() {
            return None;
        }
        let slope = Vec2::new(-n.x / n.y, -n.z / n.y);
        Some(Incline { from: t[0], slope })
    }

    pub fn surface(plane: Option<Self>, top: f32, floor: f32) -> Surface {
        let Some(p) = plane else {
            return Surface::FLAT;
        };
        Surface {
            centre: p.y - top,
            slope: p.slope,
            floor: top - floor,
        }
    }

    pub fn order(a: Option<Self>, b: Option<Self>) -> std::cmp::Ordering {
        let key = |p: Option<Self>| p.map(|p| [p.y, p.slope.x, p.slope.y]);
        match (key(a), key(b)) {
            (Some(a), Some(b)) => a
                .iter()
                .zip(b)
                .map(|(x, y)| x.total_cmp(&y))
                .find(|o| o.is_ne())
                .unwrap_or(std::cmp::Ordering::Equal),
            (a, b) => a.is_some().cmp(&b.is_some()),
        }
    }
}

/// The plane a merged top follows, from two tops `(max, plane)`: the higher one's,
/// or on a level pair the steeper one's.
/// A higher top with no plane (unwalkable, a low lip) has none: a plane under it
/// is a lower face, never its top.
pub(super) fn top_plane(a: (f32, Option<Plane>), b: (f32, Option<Plane>)) -> Option<Plane> {
    let steepness = |p: Option<Plane>| p.map_or(-1.0, |p| p.slope.length_squared());
    if b.0 > a.0 + TOP_EPS {
        b.1
    } else if a.0 > b.0 + TOP_EPS {
        a.1
    } else if steepness(b.1) > steepness(a.1) {
        b.1
    } else {
        a.1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(y: f32) -> Option<Plane> {
        Some(Plane {
            y,
            slope: Vec2::ZERO,
        })
    }

    #[test]
    fn a_triangle_gives_its_plane_at_the_cell_centre() {
        let tri = [
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(0.0, 0.3, 1.0),
        ];
        let p = Plane::of(tri)
            .expect("not vertical")
            .at(Vec2::new(0.5, 0.5));
        assert!((p.y - 0.15).abs() < 1e-6);
        assert!((p.slope - Vec2::new(0.0, 0.3)).length() < 1e-6);
        let wall = [Vec3::ZERO, Vec3::X, Vec3::Y];
        assert!(Plane::of(wall).is_none());
        // A big wall whose normal keeps a rounding-level y is still a wall: the
        // tolerance scales with the normal's length.
        let big = [Vec3::ZERO, Vec3::X * 100.0, Vec3::new(0.0, 100.0, 1e-6)];
        assert!(Plane::of(big).is_none());
    }

    #[test]
    fn tops_exactly_top_eps_apart_are_level() {
        let up_z = Some(Plane {
            y: 0.0,
            slope: Vec2::new(0.0, 0.3),
        });
        let up_x = Some(Plane {
            y: 0.0,
            slope: Vec2::new(0.3, 0.0),
        });
        assert_eq!(top_plane((0.0, up_z), (TOP_EPS, flat(0.0))), up_z);
        assert_eq!(top_plane((TOP_EPS, flat(0.0)), (0.0, up_z)), up_z);
        assert_eq!(top_plane((0.0, up_z), (0.0, up_x)), up_z, "first on a tie");
    }

    #[test]
    fn the_higher_top_wins_and_a_level_pair_keeps_the_steeper() {
        let ramp = Some(Plane {
            y: -0.15,
            slope: Vec2::new(0.0, 0.3),
        });
        assert_eq!(top_plane((0.0, flat(0.0)), (0.2, flat(0.2))), flat(0.2));
        assert_eq!(top_plane((0.0, flat(0.0)), (0.0, ramp)), ramp);
        assert_eq!(top_plane((0.0, ramp), (0.0, flat(0.0))), ramp);
        assert_eq!(top_plane((0.0, flat(0.0)), (0.2, None)), None);
        assert_eq!(top_plane((0.0, None), (0.0, flat(0.0))), flat(0.0));
    }
}
