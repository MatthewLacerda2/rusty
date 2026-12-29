use glam::{Mat4, Quat, Vec2, Vec3};

use super::{UvSpan, Vertex};

/// Two triangles: `size` metres from a corner, over `turns` of UV0.
fn quad(sides: [Vec3; 2], turns: [Vec2; 2]) -> Vec<Vertex> {
    let at = |a: f32, b: f32| {
        let uv = turns[0] * a + turns[1] * b;
        Vertex::new(sides[0] * a + sides[1] * b, Vec3::Z, uv.to_array())
    };
    vec![at(0.0, 0.0), at(1.0, 0.0), at(1.0, 1.0), at(0.0, 1.0)]
}

const QUAD: [u32; 6] = [0, 1, 2, 0, 2, 3];

fn near(got: [f32; 2], want: [f32; 2]) -> bool {
    got.iter()
        .zip(want)
        .all(|(g, w)| (g - w).abs() < 1e-3 * w.max(1.0))
}

#[test]
fn a_turn_of_uv0_is_measured_along_each_axis_and_follows_the_objects_scale() {
    let wall = quad([Vec3::X * 20.0, Vec3::Y * 4.0], [Vec2::X * 5.0, Vec2::Y]);
    let span = UvSpan::of(&wall, &QUAD);
    assert_eq!(span.metres(Mat4::IDENTITY), [4.0, 4.0]);
    let tall = Mat4::from_scale(Vec3::new(1.0, 3.0, 9.0));
    assert_eq!(span.metres(tall), [4.0, 12.0], "stretched on its own axis");
    let turned = Mat4::from_rotation_y(0.7) * tall;
    assert!(near(span.metres(turned), [4.0, 12.0]));
}

#[test]
fn a_mesh_of_mixed_densities_takes_the_farthest_step() {
    let mut mesh = quad([Vec3::X, Vec3::Y], [Vec2::X * 8.0, Vec2::Y * 8.0]);
    mesh.extend(quad([Vec3::Z * 3.0, Vec3::Y], [Vec2::X, Vec2::Y]));
    let indices: Vec<u32> = QUAD.into_iter().chain(QUAD.map(|i| i + 4)).collect();
    let span = UvSpan::of(&mesh, &indices);
    assert_eq!(span.metres(Mat4::IDENTITY), [3.0, 1.0]);
    let dense = UvSpan::of(&mesh, &QUAD);
    assert_eq!(dense.metres(Mat4::IDENTITY), [0.125; 2], "its run alone");
}

#[test]
fn a_face_on_one_texel_or_with_no_finite_uv_goes_on_for_ever() {
    let wall = |turns| UvSpan::of(&quad([Vec3::X, Vec3::Y], turns), &QUAD);
    let point = wall([Vec2::ZERO; 2]);
    let line = wall([Vec2::X, Vec2::ZERO]);
    let nan = wall([Vec2::NAN, Vec2::Y]);
    for span in [point, line, nan] {
        assert_eq!(span.metres(Mat4::IDENTITY), [f32::INFINITY; 2]);
    }
}

#[test]
fn what_shows_nothing_measures_nothing() {
    let none = [0.0; 2];
    assert_eq!(UvSpan::of(&[], &[]).metres(Mat4::IDENTITY), none);
    let sliver = quad([Vec3::X * 10.0, Vec3::new(10.0, 1e-6, 0.0)], [Vec2::X; 2]);
    assert_eq!(UvSpan::of(&sliver, &QUAD).metres(Mat4::IDENTITY), none);
    let wall = quad([Vec3::X, Vec3::Y], [Vec2::X, Vec2::Y]);
    let broken = UvSpan::of(&wall, &[0, 1, 99, 0]);
    assert_eq!(broken.metres(Mat4::IDENTITY), none, "no such vertex");
}

/// Askew quads under scaled, turned and sheared placements, against each step transformed.
#[test]
fn no_step_is_longer_than_measured() {
    for seed in 0..500 {
        let r = |i: i32| ((seed * 37 + i * 101) % 97) as f32 / 48.0 - 1.0;
        let sides = [Vec3::new(r(1), r(2), r(3)), Vec3::new(r(4), r(5), r(6))];
        // The quad's own sides are whole turns, so each is one step.
        let span = UvSpan::of(&quad(sides, [Vec2::X, Vec2::Y]), &QUAD);
        let scale = Vec3::new(r(7), r(8), r(9)) * 4.0;
        let turn = Quat::from_euler(glam::EulerRot::XYZ, r(10) * 3.0, r(11) * 3.0, 0.4);
        let parent = Mat4::from_scale(Vec3::new(3.0, 1.0, 0.5));
        let world = parent * Mat4::from_scale_rotation_translation(scale, turn, Vec3::ONE);
        let metres = span.metres(world);
        for (side, got) in sides.into_iter().zip(metres) {
            let step = world.transform_vector3(side).length();
            assert!(step <= got * 1.001 + 1e-4, "seed {seed}: {step} over {got}");
        }
    }
}
