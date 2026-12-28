use rapier3d::parry::query::{DefaultQueryDispatcher, PersistentQueryDispatcher};
use rapier3d::parry::shape::{
    Compound, ConvexPolyhedron, Cuboid, Cylinder, Shape, SharedShape, TriMesh,
};
use rapier3d::prelude::{ContactData, ContactManifoldData, Pose, Vector};

use super::{Manifold, Rolling};

const PREDICTION: f32 = 0.002;

/// An upright prism of radius 1 and height 1 about the origin.
fn prism(sides: usize) -> ConvexPolyhedron {
    let corner = |i: usize, y| {
        let angle = std::f32::consts::TAU * i as f32 / sides as f32;
        Vector::new(angle.cos(), y, angle.sin())
    };
    let points: Vec<Vector> = (0..sides)
        .flat_map(|i| [corner(i, -0.5), corner(i, 0.5)])
        .collect();
    ConvexPolyhedron::from_convex_hull(&points).expect("a hull")
}

type Dispatcher<'a> = &'a dyn PersistentQueryDispatcher<ContactManifoldData, ContactData>;

fn touch(by: Dispatcher, pos12: &Pose, g1: &dyn Shape, g2: &dyn Shape) -> Vec<Manifold> {
    let mut manifolds = Vec::new();
    by.contact_manifolds(pos12, g1, g2, PREDICTION, &mut manifolds, &mut None)
        .expect("a supported pair");
    manifolds
}

/// The lower shape's contact points, seen from above, and the largest error of a gap.
fn footprint(manifolds: &[Manifold], gap: f32, flip: bool) -> (Vec<(f32, f32)>, f32) {
    let points = || manifolds.iter().flat_map(|m| &m.points);
    let error = points().map(|p| (p.dist - gap).abs()).fold(0.0, f32::max);
    let low = points().map(|p| if flip { p.local_p2 } else { p.local_p1 });
    (low.map(|p| (p.x, p.z)).collect(), error)
}

/// The area of the convex shape whose corners `points` hold, in any order.
fn area(points: &[(f32, f32)]) -> f32 {
    let n = points.len() as f32;
    let (sx, sz) = points
        .iter()
        .fold((0.0, 0.0), |s, p| (s.0 + p.0, s.1 + p.1));
    let (cx, cz) = (sx / n, sz / n);
    let mut round: Vec<_> = points.iter().map(|p| (p.0 - cx, p.1 - cz)).collect();
    round.sort_by(|a, b| a.1.atan2(a.0).total_cmp(&b.1.atan2(b.0)));
    let next = round.iter().cycle().skip(1);
    round
        .iter()
        .zip(next)
        .map(|(a, b)| a.0 * b.1 - a.1 * b.0)
        .sum::<f32>()
        / 2.0
}

const GAP: f32 = 0.001;

fn above(x: f32) -> Pose {
    Pose::translation(x, 1.0 + GAP, 0.0)
}

#[test]
fn a_hulls_contact_covers_all_the_area_it_shares() {
    let (hull, cube) = (prism(12), Cuboid::new(Vector::new(2.0, 0.5, 2.0)));
    // A regular twelve-sided polygon of radius 1 has an area of 3; half of it, over an edge.
    let cases: [(&str, &dyn Shape, &dyn Shape, f32, f32); 5] = [
        ("hull on box", &cube, &hull, 0.0, 3.0),
        ("box on hull", &hull, &cube, 0.0, 3.0),
        ("hull half over the box's edge", &cube, &hull, 2.0, 1.5),
        ("box over half the hull", &hull, &cube, 2.0, 1.5),
        ("hull on hull", &hull, &hull, 0.0, 3.0),
    ];
    for (what, low, high, x, want) in cases {
        let (points, error) = footprint(
            &touch(&Rolling::default(), &above(x), low, high),
            GAP,
            false,
        );
        assert!((area(&points) - want).abs() < 0.01, "{what}: {points:?}");
        assert!(error < 1e-5, "{what}: a gap is off by {error}");
    }
}

#[test]
fn a_hull_inside_a_compound_or_on_a_mesh_keeps_its_corners() {
    let part = |shape: SharedShape| Compound::new(vec![(Pose::IDENTITY, shape)]);
    let (hull, cube) = (prism(12), Cuboid::new(Vector::new(2.0, 0.5, 2.0)));
    let pieces = part(SharedShape::new(hull.clone()));
    let tray = part(SharedShape::new(cube));
    let corners = [(-2.0, -2.0), (-2.0, 2.0), (2.0, 2.0), (2.0, -2.0)];
    let corners = corners.map(|(x, z)| Vector::new(x, 0.5, z)).to_vec();
    let mesh = TriMesh::new(corners, vec![[0, 1, 2], [0, 2, 3]]).expect("a mesh");
    let cases: [(&str, &dyn Shape, &dyn Shape); 5] = [
        ("a compound on a box", &cube, &pieces),
        ("a compound on a compound", &tray, &pieces),
        ("a hull on a compound", &tray, &hull),
        ("a compound on a mesh", &mesh, &pieces),
        ("a hull on a mesh", &mesh, &hull),
    ];
    for (what, low, high) in cases {
        let up = above(0.0);
        for (flip, pos12, g1, g2) in [(false, up, low, high), (true, up.inverse(), high, low)] {
            let manifolds = touch(&Rolling::default(), &pos12, g1, g2);
            let (points, _) = footprint(&manifolds, GAP, flip);
            let far = |dir: (f32, f32)| {
                let along = points.iter().map(|p| p.0 * dir.0 + p.1 * dir.1);
                along.fold(f32::MIN, f32::max)
            };
            for dir in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                assert!((far(dir) - 1.0).abs() < 1e-3, "{what}, {flip}: {points:?}");
            }
        }
    }
}

#[test]
fn a_hull_with_no_many_sided_face_in_touch_meets_as_parry_has_it() {
    let (four, twelve) = (prism(4), prism(12));
    let (cube, pillar) = (Cuboid::new(Vector::splat(0.5)), Cylinder::new(0.5, 0.6));
    let lying = Pose::rotation(Vector::X * std::f32::consts::FRAC_PI_2);
    let mut met = 0;
    for step in 0..60 {
        let turn = Vector::new(0.1, 0.7, 0.3) * (step as f32 * 0.21);
        let upright = Pose::new(Vector::new(0.1, 0.99, 0.2), turn);
        let mut side = lying;
        side.translation = Vector::new(0.02 * step as f32, 1.4, 0.0);
        let pairs: [(&Pose, &dyn Shape, &dyn Shape); 3] = [
            (&upright, &four, &cube),
            (&upright, &pillar, &four),
            (&side, &cube, &twelve),
        ];
        for (pos12, g1, g2) in pairs {
            let points = |by| {
                let all = touch(by, pos12, g1, g2);
                let points = all.iter().flat_map(|m| &m.points);
                points
                    .map(|p| (p.local_p1, p.local_p2, p.dist))
                    .collect::<Vec<_>>()
            };
            let (ours, parrys) = (points(&Rolling::default()), points(&DefaultQueryDispatcher));
            assert_eq!(ours, parrys, "{pos12:?}");
            met += ours.len();
        }
    }
    assert!(met > 100, "only {met} points compared");
}
