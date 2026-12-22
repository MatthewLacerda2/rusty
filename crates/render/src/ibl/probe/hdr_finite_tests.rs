use glam::{Quat, Vec3};

use crate::ibl::cubemap_capture::{decode_half_texels, HALF_MAX};
use crate::project_cubemap;
use rusty_components::{MaterialAsset, MaterialComponent};
use rusty_scene::lighting::sh::Sh9;
use rusty_scene::{MeshComponent, Scene};

const RES: u32 = 16;
const NORMALS: [Vec3; 6] = [
    Vec3::X,
    Vec3::NEG_X,
    Vec3::Y,
    Vec3::NEG_Y,
    Vec3::Z,
    Vec3::NEG_Z,
];

fn closed_room(albedo: [f32; 3], emissive: [f32; 3]) -> Scene {
    let mut scene = Scene::new();
    scene.materials.insert(
        "wall".into(),
        MaterialAsset {
            base_color: albedo,
            emissive,
            ..MaterialAsset::default()
        },
    );
    for (i, axis) in NORMALS.iter().enumerate() {
        let scale = Vec3::splat(20.0) - axis.abs() * 19.5;
        add_box(&mut scene, &format!("Wall{i}"), *axis * 6.0, scale, "wall");
    }
    scene
}

fn add_box(scene: &mut Scene, name: &str, pos: Vec3, scale: Vec3, material: &str) {
    let (vertices, indices) = rusty_components::mesh::primitives::generate_box(1.0, 1.0, 1.0);
    let id = scene.add_entity(name.to_string());
    scene
        .world
        .set_mesh(id, Some(MeshComponent::new("Box", vertices, indices)));
    scene.world.set_static(id, true);
    {
        let mut t = scene.world.transform_mut(id).unwrap();
        (t.position, t.scale, t.rotation) = (pos, scale, Quat::IDENTITY);
    }
    scene
        .world
        .set_material(id, Some(MaterialComponent::new(material)));
}

fn finite(sh: &Sh9) -> bool {
    sh.coeffs.iter().flatten().all(|c| c.is_finite())
}

#[test]
fn a_bad_half_texel_is_filtered_at_the_capture() {
    let texel = |r: u16| [r, 0x3c00, 0xbc00, 0x3c00].map(u16::to_le_bytes).concat();
    let bytes = [0x7e00, 0x7c00, 0xfc00].map(texel).concat();
    let got = decode_half_texels(&bytes);
    assert_eq!(got[0], Vec3::new(0.0, 1.0, 0.0), "NaN is black, -1 is zero");
    assert_eq!(got[1].x, HALF_MAX, "+inf is held at the largest half");
    assert_eq!(got[2].x, 0.0, "-inf is zero");
}

#[test]
fn gpu_a_capture_in_a_room_of_radiance_10_keeps_10() {
    let Some(mut renderer) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let scene = closed_room([0.0; 3], [10.0; 3]);
    let capture = renderer.capture_static_cubemap(&scene, Vec3::ZERO, RES);
    for face in &capture.faces {
        assert!(
            face.iter().all(|t| (t.x - 10.0).abs() < 0.05),
            "{:?}",
            face[0]
        );
    }
    let sh = project_cubemap(&capture);
    for n in NORMALS {
        let e = sh.eval(n) / std::f32::consts::PI;
        assert!(
            (e - Vec3::splat(10.0)).abs().max_element() < 0.3,
            "{n}: {e}"
        );
    }
}

#[test]
fn gpu_an_emissive_past_the_half_range_stays_finite() {
    let Some(mut renderer) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let mut scene = closed_room([0.5; 3], [0.0; 3]);
    scene.materials.insert(
        "sun".into(),
        MaterialAsset {
            emissive: [100_000.0; 3],
            ..MaterialAsset::default()
        },
    );
    add_box(
        &mut scene,
        "Sun",
        Vec3::new(0.0, 3.0, 2.0),
        Vec3::ONE,
        "sun",
    );
    let capture = renderer.capture_static_cubemap(&scene, Vec3::ZERO, RES);
    let texels = || capture.faces.iter().flatten();
    assert!(texels().all(|t| t.is_finite() && t.max_element() <= HALF_MAX));
    assert!(
        texels().any(|t| t.x >= 60000.0),
        "the sun is held, not dropped"
    );
    assert!(finite(&project_cubemap(&capture)));

    let probe = rusty_scene::ReflectionProbe::new(Vec3::ZERO, Vec3::splat(5.0));
    let bytes = renderer.bake_reflection(&scene, &probe, RES).bytes;
    let cube = crate::ibl::cubemap::parse_ktx2_cubemap_mips(&bytes)
        .unwrap()
        .decoded();
    let decode = crate::ibl::reflection_prefilter::source::decode_face;
    for level in &cube.mips {
        assert!(
            decode(level).iter().all(|t| t.is_finite()),
            "every mip is finite"
        );
    }
}

#[test]
fn gpu_a_sky_only_reflection_capture_keeps_the_sky() {
    let Some(mut renderer) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let scene = rusty_scene::Scene::new();
    let probe = rusty_scene::ReflectionProbe::new(Vec3::ZERO, Vec3::splat(5.0));
    let bytes = renderer.bake_reflection(&scene, &probe, RES).bytes;
    let cube = crate::ibl::cubemap::parse_ktx2_cubemap_mips(&bytes)
        .unwrap()
        .decoded();
    let texels = crate::ibl::reflection_prefilter::source::decode_face(&cube.mips[0]);
    for face in texels.chunks_exact((RES * RES) as usize) {
        let mean = face.iter().sum::<Vec3>() / face.len() as f32;
        assert!(mean.is_finite() && mean.max_element() > 0.01, "{mean}");
    }
}
