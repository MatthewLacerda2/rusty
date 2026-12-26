use glam::{Mat4, Vec3};

use super::{screen_height, Lens};
use crate::{SmallLimits, SmallObjectCull};
use rusty_components::Projection;
use rusty_scene::Camera;

/// The rule with the tangent taken for each object, which a view's lens must match bit for bit.
fn per_object(size: f32, distance: f32, fov: f32, projection: Projection) -> f32 {
    if let Projection::Orthographic { size: half } = projection {
        return size / (2.0 * half);
    }
    let half_fov = (fov.to_radians() * 0.5).tan();
    match distance * half_fov {
        d if d > 0.0 => size / (2.0 * d),
        _ => f32::INFINITY,
    }
}

const DISTANCES: [f32; 9] = [0.0, 1e-3, 0.7, 3.0, 17.3, 250.0, 999.9, 1e6, f32::INFINITY];
const SIZES: [f32; 7] = [0.0, 0.013, 0.4, 1.0, 7.77, 120.0, 1e5];
const FOVS: [f32; 9] = [0.0, 1.0, 33.3, 60.0, 75.0, 90.0, 137.0, 179.0, f32::NAN];
const LIMITS: [f32; 5] = [0.0, 0.001, 0.04, 0.5, 2.0];

fn views() -> impl Iterator<Item = (f32, Projection)> {
    let ortho = [0.01, 5.0, 300.0].map(|size| Projection::Orthographic { size });
    let projections = [Projection::Perspective].into_iter().chain(ortho);
    projections.flat_map(|p| FOVS.map(|fov| (fov, p)))
}

#[test]
fn one_tangent_a_view_measures_and_culls_as_one_an_object_did() {
    let eye = Vec3::new(2.0, -1.0, 4.0);
    for (fov, projection) in views() {
        let mut cam = Camera::new(eye, -90.0, 0.0);
        (cam.fov, cam.projection) = (fov, projection);
        let (lens, cull) = (Lens::of(&cam), SmallObjectCull::from_camera(&cam));
        for (d, size) in DISTANCES.iter().flat_map(|&d| SIZES.map(|s| (d, s))) {
            let centre = eye + Vec3::X * d;
            let distance = centre.distance(eye);
            let was = per_object(size, distance, fov, projection);
            let at = format!("{fov}° {projection:?}, {size} m at {d} m");
            let now = [
                lens.relative_height(size, distance),
                screen_height(size, eye, lens, Mat4::from_translation(centre)),
                cull.share(centre, size).unwrap(),
            ];
            assert_eq!(now.map(f32::to_bits), [was.to_bits(); 3], "{at}");
            for min_screen_size in LIMITS {
                let limits = SmallLimits {
                    max_draw_distance: 0.0,
                    min_screen_size,
                };
                let culled = min_screen_size > 0.0 && was < min_screen_size;
                let now = cull.culls_sized(limits, centre, || size);
                assert_eq!(now, culled, "{at}, under {min_screen_size}");
            }
        }
    }
}
