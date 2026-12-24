//! A Triplanar box reads its image upright and unmirrored on all six faces, each seen
//! head-on, a floor and a ceiling facing -Z. Skips without an adapter.

use crate::gpu::normal_convention::fixtures::gltf_map;
use crate::temp::file;
use glam::{Quat, Vec3};
use rusty::components::mesh::primitives::generate_box;
use rusty::components::{LightComponent, LightType};
use rusty::components::{MaterialAsset, MaterialComponent, UvMapping};
use rusty::dev::screenshot::capture;
use rusty::scene::{Camera, MeshComponent, Scene};

/// Red, green, blue and yellow quarters: top left, top right, bottom left, bottom right.
pub(super) fn quarters(file_name: &str) -> String {
    let img = image::RgbImage::from_fn(64, 64, |x, y| {
        let colour = match (x < 32, y < 32) {
            (true, true) => [255, 0, 0],
            (false, true) => [0, 255, 0],
            (true, false) => [0, 0, 255],
            (false, false) => [255, 255, 0],
        };
        image::Rgb(colour)
    });
    let path = file(file_name);
    img.save(&path).expect("write the map");
    path.to_string_lossy().into_owned()
}

pub(super) fn scene() -> Scene {
    let mut s = Scene::new();
    s.ambient_intensity = 0.0;
    crate::gpu::black_sky(&mut s);
    let id = s.add_entity("Box".to_string());
    let (vertices, indices) = generate_box(2.0, 2.0, 2.0);
    let mesh = MeshComponent::new("Box", vertices, indices);
    s.world.set_mesh(id, Some(mesh));
    s.world
        .set_material(id, Some(MaterialComponent::new("m".to_string())));
    let material = MaterialAsset {
        base_color: [0.0; 3],
        emissive: [1.0; 3],
        emissive_map: Some(quarters("rusty_3076_quarters.png").into()),
        uv_mapping: UvMapping::Triplanar,
        world_size: 2.0,
        offset: [0.5, 0.5],
        ..MaterialAsset::default()
    };
    s.materials.insert("m".to_string(), material);
    s
}

/// Each face's outward axis, the viewer's up on it, and the yaw and pitch that look back.
pub(super) const FACES: [(&str, Vec3, Vec3, f32, f32); 6] = [
    ("+z", Vec3::Z, Vec3::Y, -90.0, 0.0),
    ("-z", Vec3::NEG_Z, Vec3::Y, 90.0, 0.0),
    ("+x", Vec3::X, Vec3::Y, 180.0, 0.0),
    ("-x", Vec3::NEG_X, Vec3::Y, 0.0, 0.0),
    ("floor", Vec3::Y, Vec3::NEG_Z, -90.0, -89.0),
    ("ceiling", Vec3::NEG_Y, Vec3::Z, -90.0, 89.0),
];

/// The frame of the box seen head-on from `eye`, or `None` without an adapter.
pub(super) fn look(
    scene: &Scene,
    eye: Vec3,
    yaw: f32,
    pitch: f32,
    name: &str,
) -> Option<image::RgbImage> {
    let path = file(&format!("rusty_3076_{name}.png"));
    let cam = Camera::new(eye, yaw, pitch);
    if !capture(scene, &cam, &path, 96, 96).expect("capture") {
        eprintln!("[triplanar-faces] no GPU adapter, skipping");
        return None;
    }
    Some(image::open(&path).expect("open").to_rgb8())
}

/// Which quarter's colour a pixel is nearest: `R`, `G`, `B` or `Y`.
pub(super) fn name(p: &image::Rgb<u8>) -> char {
    let [r, g, b] = p.0.map(|c| c > 100);
    match (r, g, b) {
        (true, true, false) => 'Y',
        (true, false, false) => 'R',
        (false, true, false) => 'G',
        (false, false, true) => 'B',
        _ => '?',
    }
}

#[test]
fn every_face_reads_the_image_as_it_was_painted() {
    let scene = scene();
    for (face, out, _, yaw, pitch) in FACES {
        let Some(img) = look(&scene, out * 4.0, yaw, pitch, face) else {
            return;
        };
        let seen = [(40, 40), (56, 40), (40, 56), (56, 56)].map(|(x, y)| name(img.get_pixel(x, y)));
        assert_eq!(seen, ['R', 'G', 'B', 'Y'], "{face}");
    }
}

/// A dome under a sun from the viewer's upper right is bright on its upper right.
#[test]
fn every_face_tilts_its_normal_map_with_the_image() {
    let map = gltf_map();
    for (face, out, up, yaw, pitch) in FACES {
        let mut scene = scene();
        let material = scene.materials.get_mut("m").expect("material");
        (material.emissive, material.emissive_map) = ([0.0; 3], None);
        (material.base_color, material.roughness) = ([0.8; 3], 1.0);
        material.normal_map = Some(map.clone().into());
        let right = up.cross(out);
        for (side, toward) in [("up", up), ("right", right)] {
            let sun = scene.add_entity(format!("Sun {side}"));
            let light = LightComponent {
                light_type: LightType::Directional,
                intensity: 2.0,
                range: 0.0,
                ..rusty::edit::authoring::default_light()
            };
            scene.world.set_light(sun, Some(light));
            let down = -(out + toward).normalize();
            scene.world.transform_mut(sun).unwrap().rotation =
                Quat::from_rotation_arc(Vec3::NEG_Z, down);
            let name = format!("{face}_lit_{side}");
            let Some(img) = look(&scene, out * 4.0, yaw, pitch, &name) else {
                return;
            };
            let mean = |x: u32, y: u32| {
                crate::gpu::mean(&image::imageops::crop_imm(&img, x, y, 10, 10).to_image())
            };
            let (near, far) = match side {
                "up" => (mean(43, 33), mean(43, 53)),
                _ => (mean(53, 43), mean(33, 43)),
            };
            assert!(near > far + 20.0, "{face} {side}: {near:.1} vs {far:.1}");
            scene.world.set_light(sun, None);
        }
    }
}
