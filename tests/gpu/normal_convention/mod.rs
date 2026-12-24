//! A normal map's green is up (glTF's convention): a dome lit from above is bright on its
//! upper side on a primitive, on a glTF with and without `TANGENT`, and under `Triplanar`,
//! from a baked map and a hand-made one. Skips without an adapter.

pub(crate) mod fixtures;

use crate::temp::file;
use fixtures::{baked_map, gltf_map, gltf_quad};
use glam::{Quat, Vec3};
use rusty::components::mesh::primitives::generate_box;
use rusty::components::UvMapping;
use rusty::components::{LightComponent, LightType, MaterialAsset, MaterialComponent};
use rusty::dev::screenshot::capture;
use rusty::scene::{Camera, MeshComponent, Scene};
use std::path::Path;

/// `mesh` facing the camera under a sun from 45° above, wearing `map`.
fn scene(mesh: MeshComponent, map: &str, uv_mapping: UvMapping) -> Scene {
    let mut s = Scene::new();
    s.ambient_intensity = 0.0;
    crate::gpu::black_sky(&mut s);
    let id = s.add_entity("Face".to_string());
    s.world.set_mesh(id, Some(mesh));
    s.world
        .set_material(id, Some(MaterialComponent::new("m".to_string())));
    let material = MaterialAsset {
        base_color: [0.8; 3],
        roughness: 1.0,
        normal_map: Some(map.to_string().into()),
        uv_mapping,
        // One repeat across the 2 m face, the dome at its centre.
        world_size: 2.0,
        offset: [0.5, 0.5],
        ..MaterialAsset::default()
    };
    let material = match uv_mapping {
        UvMapping::Uv0 => MaterialAsset {
            offset: [0.0; 2],
            ..material
        },
        _ => material,
    };
    s.materials.insert("m".to_string(), material);
    let sun = s.add_entity("Sun".to_string());
    let light = LightComponent {
        light_type: LightType::Directional,
        intensity: 2.0,
        range: 0.0,
        ..rusty::edit::authoring::default_light()
    };
    s.world.set_light(sun, Some(light));
    let down = Vec3::new(0.0, -1.0, -1.0).normalize();
    s.world.transform_mut(sun).unwrap().rotation = Quat::from_rotation_arc(Vec3::NEG_Z, down);
    s
}

/// The frame's upper and lower slopes of the dome, or `None` without an adapter.
fn halves(scene: &Scene, out: &Path) -> Option<(f64, f64)> {
    let cam = Camera::new(Vec3::new(0.0, 0.0, 3.0), -90.0, 0.0);
    if !capture(scene, &cam, out, 96, 96).expect("capture") {
        return None;
    }
    let img = image::open(out).expect("open").to_rgb8();
    let mean = |y0: u32| {
        let view = image::imageops::crop_imm(&img, 42, y0, 12, 10).to_image();
        crate::gpu::mean(&view)
    };
    Some((mean(32), mean(54)))
}

#[test]
fn a_dome_is_bright_on_its_upper_side_on_every_route() {
    let primitive = || {
        let (vertices, indices) = generate_box(2.0, 2.0, 0.2);
        MeshComponent::new("Box", vertices, indices)
    };
    for (from, map) in [("baked", baked_map()), ("gltf", gltf_map())] {
        let meshes = [
            ("primitive", primitive(), UvMapping::Uv0),
            ("gltf without tangents", gltf_quad(false), UvMapping::Uv0),
            ("gltf with tangents", gltf_quad(true), UvMapping::Uv0),
            ("triplanar", primitive(), UvMapping::Triplanar),
        ];
        for (on, mesh, mapping) in meshes {
            let out = file(&format!("rusty_3074_{from}_{}.png", on.replace(' ', "_")));
            let Some((top, bottom)) = halves(&scene(mesh, &map, mapping), &out) else {
                eprintln!("[normal-convention] no GPU adapter, skipping");
                return;
            };
            eprintln!("[normal-convention] {from} on {on}: top {top:.1} bottom {bottom:.1}");
            assert!(
                top > bottom + 20.0,
                "{from} on {on}: {top:.1} vs {bottom:.1}"
            );
        }
    }
}
