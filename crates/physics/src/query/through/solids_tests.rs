use super::*;
use rusty_components::{ColliderComponent, ColliderShape};
use rusty_scene::Scene;

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-3
}

/// A 4 m square at `z`, facing back along the ray when `towards`.
fn sheet(z: f32, towards: bool) -> (Vec<Vec3>, Vec<[u32; 3]>) {
    let corners = [(-2.0, -2.0), (2.0, -2.0), (2.0, 2.0), (-2.0, 2.0)];
    let points = corners.map(|(x, y)| Vec3::new(x, y, z)).to_vec();
    let faces = match towards {
        true => vec![[0, 2, 1], [0, 3, 2]],
        false => vec![[0, 1, 2], [0, 2, 3]],
    };
    (points, faces)
}

fn mesh(sheets: &[(f32, bool)]) -> TriMesh {
    let (mut points, mut faces) = (Vec::new(), Vec::new());
    for &(z, towards) in sheets {
        let (p, f) = sheet(z, towards);
        let base = points.len() as u32;
        points.extend(p);
        faces.extend(f.iter().map(|t| t.map(|i| i + base)));
    }
    TriMesh::new(points, faces).unwrap()
}

/// `(enter, exit)` on a ray along +z from z = 0.
fn met(shape: &dyn Shape, length: f32) -> Vec<(f32, f32)> {
    let (ray, pose) = (Ray::new(Vec3::new(0.3, 0.1, 0.0), Vec3::Z), Pose::IDENTITY);
    let hit = shape.cast_ray_and_get_normal(&pose, &ray, length, true);
    let mut solids = Vec::new();
    let mut each = |s: Solid| solids.push((s.enter, s.exit));
    if let Some(hit) = hit {
        solids_of(1, (shape, &pose), &ray, &hit, length, &mut each);
    }
    solids
}

fn same(got: &[(f32, f32)], want: &[(f32, f32)]) {
    let pairs = got.iter().zip(want);
    let all = pairs.clone().all(|(g, w)| near(g.0, w.0) && near(g.1, w.1));
    assert!(got.len() == want.len() && all, "{got:?}, not {want:?}");
}

#[test]
fn an_open_mesh_is_met_from_either_side_with_no_metres() {
    same(&met(&mesh(&[(3.0, true)]), 10.0), &[(3.0, 3.0)]);
    same(&met(&mesh(&[(3.0, false)]), 10.0), &[(3.0, 3.0)]);
}

#[test]
fn a_mesh_is_read_wall_by_wall() {
    let rooms = mesh(&[(2.0, true), (3.0, false), (6.0, true), (6.5, false)]);
    same(&met(&rooms, 10.0), &[(2.0, 3.0), (6.0, 6.5)]);
}

#[test]
fn a_closed_solid_the_ray_ends_in_counts_to_the_end() {
    let wall = mesh(&[(2.0, true), (5.0, false)]);
    same(&met(&wall, 4.0), &[(2.0, 4.0)]);
    same(&met(&mesh(&[(2.0, true), (5.0, true)]), 4.0), &[(2.0, 2.0)]);
    let ball = Ball::new(1.0);
    assert!(met(&ball, 10.0).is_empty(), "started inside");
}

/// A static box `size` at z = 5, turned `yaw` about y.
fn boxed(size: Vec3, yaw: f32, trigger: bool) -> PhysicsWorld {
    let mut scene = Scene::new();
    let id = scene.add_entity("Box".to_string());
    let mut at = scene.world.transform_mut(id).unwrap();
    at.position = Vec3::new(0.0, 0.0, 5.0);
    at.rotation = glam::Quat::from_rotation_y(yaw);
    drop(at);
    scene.world.set_static(id, true);
    let collider = ColliderComponent {
        shape: ColliderShape::Box { size },
        is_trigger: trigger,
        ..rusty_scene::create::default_collider()
    };
    scene.world.set_collider(id, Some(collider));
    PhysicsWorld::from_scene(&scene)
}

fn all(world: &PhysicsWorld, from: Vec3) -> Vec<Solid> {
    let mut solids = Vec::new();
    world.solids_between(from, Vec3::Z * 10.0, |_| true, |s| solids.push(s));
    solids
}

#[test]
fn a_box_leaves_where_any_convex_shape_would() {
    let half = Vec3::new(3.0, 1.0, 0.4);
    let pose = Pose::from_parts(Vec3::Z * 5.0, glam::Quat::from_rotation_y(0.7));
    let ray = Ray::new(
        Vec3::new(0.3, 0.1, 0.0),
        Vec3::new(0.1, 0.05, 1.0).normalize(),
    );
    let cuboid = Cuboid::new(half);
    let enter = cuboid.cast_ray(&pose, &ray, 20.0, true).unwrap();
    for length in [20.0, enter + 0.1] {
        let cast = convex_exit(&cuboid, &pose, &ray, enter, length).map_or(length, |e| e.0);
        let slab = exit_of(&cuboid, &pose, &ray, enter, length);
        assert!(near(slab, cast) && slab > enter + 0.05, "{slab} {cast}");
    }
}

#[test]
fn a_grazed_shape_the_cast_back_misses_has_no_metres() {
    let ball = Ball::new(1.0);
    let exit = |x: f32, length: f32| {
        let ray = Ray::new(Vec3::new(x, 0.0, -5.0), Vec3::Z);
        exit_of(&ball, &Pose::IDENTITY, &ray, 4.5, length)
    };
    assert_eq!(exit(1.01, 20.0), 4.5);
    assert_eq!(exit(0.0, 5.0), 5.0, "the ray ends inside");
}

#[test]
fn a_wall_crossed_at_a_slant_is_as_thick_as_head_on() {
    let world = boxed(Vec3::new(40.0, 4.0, 0.2), 1.3, false);
    let [s] = all(&world, Vec3::ZERO)[..] else {
        panic!("one wall");
    };
    assert!(s.exit - s.enter > 0.7, "a long way through: {s:?}");
    assert!(near((s.exit - s.enter) * s.slant, 0.2), "{s:?}");
}

#[test]
fn triggers_and_what_it_starts_inside_are_looked_past() {
    let size = Vec3::splat(2.0);
    let met = |world: &PhysicsWorld, from: f32| all(world, Vec3::Z * from).len();
    assert_eq!(met(&boxed(size, 0.0, true), 0.0), 0);
    let solid = boxed(size, 0.0, false);
    assert_eq!((met(&solid, 0.0), met(&solid, 5.0)), (1, 0));
}
