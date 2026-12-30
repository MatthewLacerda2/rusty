//! A box probe captured off its box's middle projects right through the shader: a mirror
//! shows a mark on the wall where geometry says, the box straight or turned.

use crate::gpu::reflection_probe::per_object_screenshot::cube_ktx2;
use crate::gpu::reflection_probe::seam_screenshot::{texel_dirs, CUBE};
use glam::{Quat, Vec3};
use rusty::components::{MaterialAsset, MaterialComponent};
use rusty::dev::capture::CaptureHost;
use rusty::dev::screenshot::capture_into;
use rusty::edit::authoring::{create_entity, Primitive};
use rusty::scene::{Camera, Scene};

/// The room's walls, before its turn, and where its probe is captured.
const LO: Vec3 = Vec3::new(-6.0, 0.0, -4.0);
const HI: Vec3 = Vec3::new(6.0, 5.0, 4.0);
const FROM: Vec3 = Vec3::new(4.0, 1.6, 2.5);
/// On the far wall.
const MARK: Vec3 = Vec3::new(-2.0, 2.5, -4.0);
const RADIUS: f32 = 0.9;
/// Of the floor, which mirrors the mark into the eye.
const AT: Vec3 = Vec3::new(-1.0, 0.05, 0.0);

fn room(turn: Quat, name: &str) -> Scene {
    let mut scene = Scene::new();
    crate::gpu::black_sky(&mut scene);
    scene.ambient_intensity = 0.0;
    let mirror = MaterialAsset {
        base_color: [1.0; 3],
        metallic: 1.0,
        roughness: 0.05,
        ..MaterialAsset::default()
    };
    scene.materials.insert("mirror".to_string(), mirror);
    let floor = create_entity(&mut scene, "Floor", Some(Primitive::Box));
    {
        let mut t = scene.world.transform_mut(floor).expect("it was made");
        (t.position, t.scale, t.rotation) = (Vec3::ZERO, Vec3::new(12.0, 0.1, 8.0), turn);
    }
    let material = MaterialComponent::new("mirror".to_string());
    scene.world.set_material(floor, Some(material));
    let face = |f: usize| {
        let seen = |dir: Vec3| {
            let dir = turn.conjugate() * dir;
            let wall = FROM + dir * ((LO.z - FROM.z) / dir.z);
            match dir.z < 0.0 && wall.distance(MARK) < RADIUS {
                true => Vec3::X,
                false => Vec3::Z * 0.5,
            }
        };
        texel_dirs(f).map(seen).collect()
    };
    let cube = crate::temp::dir().join(format!("rusty_gpu_3294_{name}.ktx2"));
    std::fs::write(&cube, cube_ktx2(CUBE, face)).expect("write the cube");
    let probes = &mut scene.reflection_probes;
    let i = probes.add(turn * FROM, Vec3::ONE);
    probes.edit(i, |p| {
        // The box turns about the capture point.
        let shift = p.position - FROM;
        (p.box_min, p.box_max, p.rotation) = (LO + shift, HI + shift, turn);
    });
    probes.set_cubemap(i, cube.to_string_lossy().into_owned());
    scene
}

fn camera(turn: Quat) -> Camera {
    let way = (MARK - AT) * Vec3::new(-1.0, 1.0, -1.0);
    let (eye, at) = (turn * (AT + way * 0.7), turn * AT);
    let look = (at - eye).normalize();
    let (yaw, pitch) = (look.z.atan2(look.x), look.y.asin());
    Camera::new(eye, yaw.to_degrees(), pitch.to_degrees())
}

#[test]
fn a_probe_captured_off_its_boxs_middle_reflects_the_wall_where_it_is() {
    let mut host = CaptureHost::new();
    for (name, turn) in [("straight", 0.0f32), ("turned", 30.0)] {
        let turn = Quat::from_rotation_y(turn.to_radians());
        let path = crate::temp::dir().join(format!("rusty_gpu_3294_{name}.png"));
        let (scene, camera) = (room(turn, name), camera(turn));
        if !capture_into(&mut host, &scene, &camera, &path, 160, 96).expect("capture") {
            eprintln!("[probes] no GPU/software adapter — skipping visual assertion");
            return;
        }
        let img = image::open(&path).expect("png").to_rgb8();
        let red = |x: u32, y: u32| {
            let p = img.get_pixel(x, y);
            i32::from(p[0]) > i32::from(p[2]) + 30
        };
        let marked: Vec<(u32, u32)> = (0..160 * 96)
            .map(|k| (k % 160, k / 160))
            .filter(|&(x, y)| red(x, y))
            .collect();
        assert!(!marked.is_empty(), "{name}: no mark in {}", path.display());
        let middle = |of: fn(&(u32, u32)) -> u32| {
            marked.iter().map(of).sum::<u32>() as f32 / marked.len() as f32
        };
        let (x, y) = (middle(|p| p.0), middle(|p| p.1));
        eprintln!(
            "[probes] {name}: the mark at {x:.1}, {y:.1} ({})",
            path.display()
        );
        // Pixels: a tenth of the picture; the mark is about 30 wide.
        assert!(
            (x - 80.0).abs() < 8.0 && (y - 48.0).abs() < 8.0,
            "{name}: {x}, {y}"
        );
    }
}
