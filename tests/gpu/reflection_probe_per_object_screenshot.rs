//! Reflection probes are picked per object, Unity's way: a metal sphere in each of
//! two adjacent probe boxes (red cube left, green right), camera in the left box; each
//! sphere must reflect its own probe. No lights, no panorama.

use glam::Vec3;
use rusty::asset::lightmap_page::bc6h_level;
use rusty::components::{MaterialAsset, MaterialComponent};
use rusty::dev::capture::CaptureHost;
use rusty::dev::screenshot::capture_into;
use rusty::edit::authoring::{create_entity, Primitive};
use rusty::scene::{Camera, Scene};

pub(crate) fn solid_cube_ktx2(size: u32, rgb: [f32; 3]) -> Vec<u8> {
    let texels = vec![Vec3::from(rgb); (size * size) as usize];
    cube_ktx2(size, |_| texels.clone())
}

/// A one-mip BC6H KTX2 cubemap; face `f` (+X, -X, +Y, -Y, +Z, -Z) holds `face(f)`.
/// `size` is a multiple of 4.
pub(crate) fn cube_ktx2(size: u32, face: impl Fn(usize) -> Vec<Vec3>) -> Vec<u8> {
    const MAGIC: [u8; 12] = [
        0xAB, 0x4B, 0x54, 0x58, 0x20, 0x32, 0x30, 0xBB, 0x0D, 0x0A, 0x1A, 0x0A,
    ];
    let faces: Vec<Vec<u8>> = (0..6).map(|f| bc6h_level(size, &face(f), 1)).collect();
    let (header, index, dfd) = (80usize, 24usize, 4usize);
    let level = header + index + dfd;
    let mut buf = vec![0u8; level];
    buf[..12].copy_from_slice(&MAGIC);
    let put = |b: &mut [u8], at: usize, v: u32| b[at..at + 4].copy_from_slice(&v.to_le_bytes());
    // vkFormat BC6H_UFLOAT_BLOCK, typeSize, width, height, depth, layers, faces, levels.
    for (at, v) in [(12, 143), (16, 1), (20, size), (24, size), (36, 6), (40, 1)] {
        put(&mut buf, at, v);
    }
    put(&mut buf, 48, (header + index) as u32);
    put(&mut buf, 52, dfd as u32);
    let len = (faces[0].len() * 6) as u64;
    for (k, v) in [level as u64, len, len].into_iter().enumerate() {
        buf[header + 8 * k..header + 8 * k + 8].copy_from_slice(&v.to_le_bytes());
    }
    for f in &faces {
        buf.extend_from_slice(f);
    }
    buf
}

fn scene() -> Scene {
    let mut scene = Scene::new();
    scene.skybox_path = String::new();
    scene.ambient_color = Vec3::splat(0.05);
    scene.ambient_intensity = 0.1;
    let metal = MaterialAsset {
        base_color: [1.0, 1.0, 1.0],
        metallic: 1.0,
        roughness: 0.2,
        ..MaterialAsset::default()
    };
    scene.materials.insert("metal".to_string(), metal);
    for (x, rgb, name) in [
        (-2.0, [1.0, 0.0, 0.0], "red"),
        (2.0, [0.0, 1.0, 0.0], "green"),
    ] {
        let path = crate::temp::dir().join(format!("rusty_probe_{name}.ktx2"));
        std::fs::write(&path, solid_cube_ktx2(4, rgb)).expect("write the cube");
        let probes = &mut scene.reflection_probes;
        let i = probes.add(Vec3::new(x, 0.0, 0.0), Vec3::ONE);
        let (lo, hi) = if x < 0.0 { (-4.0, 0.0) } else { (0.0, 4.0) };
        probes.set_box(i, Vec3::new(lo, -4.0, -4.0), Vec3::new(hi, 4.0, 12.0));
        probes.set_cubemap(i, path.to_string_lossy().into_owned());
        let id = create_entity(&mut scene, name, Some(Primitive::Sphere));
        {
            let mut transform = scene.world.transform_mut(id).unwrap();
            transform.position = Vec3::new(x, 0.0, 0.0);
            transform.scale = Vec3::splat(2.0);
        }
        let material = MaterialComponent::new("metal".to_string());
        scene.world.set_material(id, Some(material));
    }
    scene
}

fn red_green(img: &image::RgbImage, x: u32, y: u32) -> (f64, f64) {
    let (mut r, mut g) = (0.0, 0.0);
    for py in y - 6..y + 6 {
        for px in x - 6..x + 6 {
            let p = img.get_pixel(px, py);
            (r, g) = (r + p[0] as f64, g + p[1] as f64);
        }
    }
    (r / 144.0, g / 144.0)
}

#[test]
fn each_object_reflects_the_probe_whose_box_holds_it() {
    let cam = Camera::new(Vec3::new(-0.5, 0.0, 8.0), -90.0, 0.0);
    let path = crate::temp::dir().join("rusty_probe_per_object.png");
    let mut host = CaptureHost::new();
    if !capture_into(&mut host, &scene(), &cam, &path, 160, 96).expect("capture") {
        eprintln!("[probes] no GPU/software adapter — skipping visual assertion");
        return;
    }
    let img = image::open(&path).expect("png").to_rgb8();
    // The camera is 1.5 m right of the red sphere and 2.5 m left of the green: red lands
    // left of the centre, green right of it.
    let (w, h) = (img.width(), img.height());
    let left = red_green(&img, w / 2 - w / 6, h / 2);
    let right = red_green(&img, w / 2 + w / 4, h / 2);
    eprintln!("[probes] left (r, g) = {left:?}, right (r, g) = {right:?}");
    assert!(
        left.0 > left.1 + 20.0,
        "left sphere must reflect red: {left:?}"
    );
    assert!(
        right.1 > right.0 + 20.0,
        "right sphere must reflect green: {right:?}"
    );
}

#[test]
fn an_object_beside_a_far_probe_reflects_it_and_not_the_sky() {
    let cam = Camera::new(Vec3::new(2.0, 0.0, 6.0), -90.0, 0.0);
    for nearer in [59, 255] {
        let mut scene = scene();
        scene.reflection_probes.clear();
        let cube = |name: &str| (crate::temp::dir().join(name).to_string_lossy()).into_owned();
        for k in 0..=nearer {
            let probes = &mut scene.reflection_probes;
            let (at, name) = match k == nearer {
                true => (Vec3::new(2.0, 0.0, 0.0), "rusty_probe_green.ktx2"),
                false => (cam.position + Vec3::Y * 3.0, "rusty_probe_red.ktx2"),
            };
            let i = probes.add(at, Vec3::ONE);
            probes.set_cubemap(i, cube(name));
        }
        let path = crate::temp::dir().join(format!("rusty_probe_far_{nearer}.png"));
        let mut host = CaptureHost::new();
        if !capture_into(&mut host, &scene, &cam, &path, 160, 96).expect("capture") {
            return;
        }
        let img = image::open(&path).expect("png").to_rgb8();
        let (r, g) = red_green(&img, img.width() / 2, img.height() / 2);
        assert!(g > r + 20.0, "with {nearer} probes nearer: ({r}, {g})");
    }
}
