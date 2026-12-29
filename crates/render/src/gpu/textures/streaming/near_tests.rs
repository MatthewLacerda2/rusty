use glam::{Mat4, Vec3};

use super::{NearView, Worn};
use crate::{transform_aabb, Frustum};
use rusty_components::rendering::camera::Projection;
use rusty_scene::Camera;

const ASPECT: f32 = 16.0 / 9.0;

fn view(cam: &Camera) -> NearView {
    let frustum = Frustum::from_view_proj(cam.projection_matrix(ASPECT) * cam.view_matrix());
    NearView::of(cam, &frustum)
}

/// What a metre of a unit box placed by `world` covers, of the view's height.
fn metre(cam: &Camera, world: Mat4) -> f32 {
    let local = (Vec3::splat(-0.5), Vec3::splat(0.5));
    let near = view(cam);
    let mut part = near.part(
        transform_aabb(local.0, local.1, world),
        Some((local, world)),
    );
    let mut worn = Worn::default();
    worn.add(&mut part, [1.0; 2]);
    worn.metre
}

fn facing_z() -> Camera {
    Camera::new(Vec3::ZERO, -90.0, 0.0)
}

/// A metre `depth` ahead, facing the camera, of the view's height.
fn ahead(cam: &Camera, depth: f32) -> f32 {
    1.0 / (2.0 * depth * (cam.fov.to_radians() * 0.5).tan())
}

#[test]
fn a_wall_the_camera_stands_beside_is_judged_where_it_is_nearest() {
    let cam = facing_z();
    // 60 m long, 2 m to the right of the eye, from behind it to far ahead.
    let place = Mat4::from_translation(Vec3::new(2.5, 0.0, -20.0));
    let wall = place * Mat4::from_scale(Vec3::new(1.0, 4.0, 60.0));
    let got = metre(&cam, wall);
    // Its middle is 20 m off, and what the camera sees of it no nearer than the view's edge.
    let edge = 2.0 * view(&cam).corner;
    let want = ahead(&cam, edge) / view(&cam).corner;
    assert!((got - want).abs() < want * 1e-3, "{got}, not {want}");
    assert!(got > 8.0 * ahead(&cam, 20.0), "far from its middle's");
}

#[test]
fn a_wall_set_at_an_angle_is_measured_to_itself_and_not_to_its_world_box() {
    let cam = facing_z();
    let turn = Mat4::from_rotation_y(45f32.to_radians());
    // Its world box holds the eye.
    let place = Mat4::from_translation(Vec3::new(5.0, 0.0, -5.0));
    let wall = place * turn * Mat4::from_scale(Vec3::new(0.2, 4.0, 40.0));
    let flat = place * Mat4::from_scale(Vec3::new(0.2, 4.0, 40.0));
    let got = metre(&cam, wall);
    assert!(
        got < ahead(&cam, cam.near) * 0.1,
        "as if at the lens: {got}"
    );
    assert!(got > metre(&cam, flat) * 0.1, "{got}");
}

#[test]
fn an_eye_inside_the_object_sees_it_from_the_near_plane() {
    let cam = facing_z();
    let got = metre(&cam, Mat4::from_scale(Vec3::splat(50.0)));
    let want = ahead(&cam, cam.near) / view(&cam).corner;
    assert!((got - want).abs() < want * 1e-3, "{got}, not {want}");
}

#[test]
fn a_parallel_camera_shows_a_metre_alike_at_any_distance() {
    let mut cam = facing_z();
    cam.projection = Projection::Orthographic { size: 5.0 };
    for z in [-1.0, -80.0] {
        let got = metre(&cam, Mat4::from_translation(Vec3::Z * z));
        assert!((got - 0.1).abs() < 1e-4, "{got} at {z}");
    }
}

/// The invariant: a short step anywhere on a box, in any direction, covers no more than measured
/// wherever the camera can see it.
#[test]
fn no_visible_step_covers_more_than_measured() {
    let cam = Camera::new(Vec3::new(1.0, 2.0, 3.0), -70.0, -15.0);
    let clip = cam.projection_matrix(ASPECT) * cam.view_matrix();
    let (mut seen, mut closest) = (0, 0.0f32);
    for seed in 0..3000i32 {
        let r = |i: i32| ((seed * 53 + i * 911) % 199) as f32 / 99.0 - 1.0;
        let size = Vec3::new(2.0 + r(1) * 1.9, 3.0 + r(2) * 2.9, 12.0 + r(3) * 11.9);
        let at = cam.position + cam.forward() * 12.0 + Vec3::new(r(4), r(5), r(6)) * 14.0;
        let turn = Mat4::from_rotation_y(r(7) * 3.0) * Mat4::from_rotation_x(r(8));
        let world = Mat4::from_translation(at) * turn * Mat4::from_scale(size);
        let got = metre(&cam, world);
        for i in 0..20 {
            let spot = Vec3::new(r(20 + i), r(50 + i), r(80 + i)) * 0.5;
            let p = world.transform_point3(spot);
            let step = Vec3::new(r(9 + i), r(40 + i), r(70 + i)).normalize_or(Vec3::X) * 1e-2;
            let on = [p - step * 0.5, p + step * 0.5].map(|p| clip.project_point3(p));
            let w = clip.mul_vec4(p.extend(1.0)).w;
            if w < cam.near * 2.0 || on[0].truncate().abs().max_element() > 1.0 {
                continue;
            }
            let across = (on[1] - on[0]).truncate() * glam::Vec2::new(ASPECT, 1.0) * 0.5;
            let share = across.length() / 1e-2;
            assert!(share <= got * 1.02, "seed {seed}: {share} over {got}");
            seen += 1;
            closest = closest.max(share / got);
        }
    }
    assert!(seen > 5000, "{seen} steps in view");
    assert!(closest > 0.7, "the measure is tight somewhere: {closest}");
}
