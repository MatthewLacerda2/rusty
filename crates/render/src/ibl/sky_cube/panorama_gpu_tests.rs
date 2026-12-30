//! A spot at 1000 in a black sky, found in the sky, in a mirror ball and in the ambient.

use glam::{Quat, Vec3};

use crate::ibl::cube_sample::{face_uv, FaceProjections};
use crate::ibl::cubemap_capture::CubemapCapture;
use crate::ibl::faces::CubemapFace;
use rusty_components::{MaterialAsset, MaterialComponent};
use rusty_scene::lighting::probe_fill::fibonacci_sphere;
use rusty_scene::{MeshComponent, Scene};
use rusty_test_support::panorama;

/// A block of texels, so a small mirror image of it still has a middle.
const SIDE: u32 = 4;

fn spot(name: &str, value: f32) -> String {
    panorama::spot(name, value, SIDE)
}

const RES: u32 = 256;
const BALL: Vec3 = Vec3::new(0.0, 0.0, -3.0);

/// A mirror ball of radius 1 at `BALL` under `path`, and nothing else.
fn ball_under(path: String) -> Scene {
    let mut scene = Scene::new();
    scene.skybox_path = path;
    let id = scene.add_entity("Ball".to_string());
    let (vertices, indices) = rusty_components::mesh::primitives::generate_sphere(1.0, 64, 64);
    let mesh = MeshComponent::new("Sphere", vertices, indices);
    scene.world.set_mesh(id, Some(mesh));
    scene.world.set_static(id, true);
    scene.world.transform_mut(id).unwrap().position = BALL;
    let mirror = MaterialAsset {
        base_color: [1.0; 3],
        metallic: 1.0,
        roughness: 0.0,
        ..MaterialAsset::default()
    };
    scene.materials.insert("mirror".into(), mirror);
    let material = MaterialComponent::new("mirror");
    scene.world.set_material(id, Some(material));
    scene
}

/// The sky's brightest value and the ball's, each with its direction, the ball's reflected.
fn seen(capture: &CubemapCapture) -> [(f32, Vec3); 2] {
    let faces = FaceProjections::new();
    let mut found = [(0.0f32, Vec3::ZERO); 2];
    let mut centre = [(0.0f32, Vec3::ZERO); 2];
    let to_ball = |dir: Vec3| {
        let along = BALL.dot(dir);
        let off = BALL.length_squared() - along * along;
        (along > 0.0 && off < 1.0).then(|| dir * (along - (1.0 - off).sqrt()) - BALL)
    };
    for pass in 0..2 {
        for (face, texels) in CubemapFace::ALL.into_iter().zip(&capture.faces) {
            for (i, texel) in texels.iter().enumerate() {
                let (u, v) = face_uv(i as u32 % RES, i as u32 / RES, RES);
                let dir = faces.direction(face, u, v);
                let (k, dir) = match to_ball(dir) {
                    Some(n) => (1, dir - n * 2.0 * dir.dot(n)),
                    None => (0, dir),
                };
                if pass == 0 {
                    found[k].0 = found[k].0.max(texel.y);
                } else if texel.y > found[k].0 * 0.5 {
                    centre[k].0 += texel.y;
                    centre[k].1 += dir * texel.y;
                }
            }
        }
    }
    for (f, (_, sum)) in found.iter_mut().zip(centre) {
        f.1 = sum.normalize_or_zero();
    }
    found
}

fn strongest(scene: &Scene) -> Vec3 {
    let sky = scene.drawn_ambient().radiance();
    let dirs = fibonacci_sphere(20_000).into_iter();
    dirs.max_by(|a, b| sky.at(*a).y.total_cmp(&sky.at(*b).y))
        .unwrap()
}

#[test]
fn gpu_a_spot_at_1000_agrees_in_the_sky_a_mirror_ball_and_the_ambient() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    // As BC6H, and as the floats an import not yet made draws.
    let blocks = spot("sky_spot.hdr", 1000.0);
    rusty_asset::texture_import::refresh(std::path::Path::new(&blocks), "").unwrap();
    for path in [blocks, spot("sky_spot.exr", 1000.0)] {
        let mut scene = ball_under(path);
        for (degrees, exposure) in [(0.0f32, 1.0), (50.0, 0.5), (325.0, 4.0)] {
            (scene.skybox.rotation, scene.skybox.exposure) = (degrees, exposure);
            let want =
                Quat::from_rotation_y(degrees.to_radians()) * Vec3::from(panorama::spot_dir(SIDE));
            let capture = r.capture_static_cubemap(&scene, Vec3::ZERO, RES);
            let [sky, ball] = seen(&capture);
            eprintln!("[spot] {degrees}: sky {sky:?} ball {ball:?} for {want}");
            // The ball's curve spreads each pixel's reflection over a few texels of the cube.
            for (name, (value, dir), close) in [("sky", sky, 0.01), ("ball", ball, 0.06)] {
                let near = (value / (1000.0 * exposure) - 1.0).abs();
                assert!(near < close, "{name} at {degrees}: {value}");
                assert!(
                    dir.dot(want) > 0.999,
                    "{name} at {degrees}: {dir} for {want}"
                );
            }
            let ambient = strongest(&scene);
            assert!(ambient.dot(want) > 0.999, "{ambient} for {want}");
        }
    }
}

#[test]
fn gpu_one_texel_at_1000_shows_at_its_value() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let scene = ball_under(panorama::spot("sky_texel.exr", 1000.0, 1));
    let [(value, _), _] = seen(&r.capture_static_cubemap(&scene, Vec3::ZERO, RES));
    // No pixel lies on the texel's very middle.
    assert!((950.0..1001.0).contains(&value), "{value}");
}
