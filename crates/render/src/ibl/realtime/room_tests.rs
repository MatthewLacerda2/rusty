//! The realtime tests' room, and a slot read back.

use glam::{Quat, Vec3};

use crate::ibl::cubemap::CUBE_FORMAT;
use crate::ibl::faces::CubemapFace;
use crate::ibl::realtime::PREFILTER_STEPS;
use crate::ibl::reflection_bake::reflection_bake_tests::colored_room;
use crate::ibl::reflection_prefilter::source::decode_face;
use crate::readback::read_mip_bytes;
use crate::Renderer;
use rusty_components::{LightComponent, LightMode, LightType, MaterialAsset, MaterialComponent};
use rusty_scene::{MeshComponent, Scene};

/// Texels: four mips of 4×4 and up.
pub(super) const RES: u32 = 32;

/// Probe 0 at the centre.
pub(super) fn lit_room() -> Scene {
    let mut scene = colored_room();
    let white = MaterialAsset {
        base_color: [1.0; 3],
        ..MaterialAsset::default()
    };
    scene.materials.insert("white".into(), white);
    let (vertices, indices) = rusty_components::mesh::primitives::generate_box(1.0, 1.0, 1.0);
    let cube = scene.add_entity("Cube".into());
    scene
        .world
        .set_mesh(cube, Some(MeshComponent::new("Box", vertices, indices)));
    scene.world.set_static(cube, true);
    {
        let mut t = scene.world.transform_mut(cube).unwrap();
        (t.position, t.scale) = (Vec3::new(0.0, 0.0, -3.0), Vec3::splat(1.5));
        t.rotation = Quat::IDENTITY;
    }
    scene
        .world
        .set_material(cube, Some(MaterialComponent::new("white")));
    let lamp = scene.add_entity("Lamp".into());
    scene.world.transform_mut(lamp).unwrap().position = Vec3::new(0.0, 1.0, -1.0);
    let light = LightComponent {
        light_type: LightType::Point,
        intensity: 30.0,
        cast_shadows: false,
        mode: LightMode::Mixed,
        ..rusty_scene::create::defaults::default_light()
    };
    scene.world.set_light(lamp, Some(light));
    let i = scene.reflection_probes.add(Vec3::ZERO, Vec3::splat(5.0));
    scene
        .reflection_probes
        .edit(i, |p| p.resolution = Some(RES));
    scene
}

/// Probe 0 made realtime and updated: its shown cube's `(slot, shift)`.
pub(super) fn update(r: &mut Renderer, scene: &Scene) -> (u32, u32) {
    r.realtime_probes
        .set(&[(0, scene.reflection_probes.probes[0].id.get())]);
    r.update_reflection_probes(scene, Vec3::ZERO);
    assert!(r.render_realtime_faces(scene, 0, &CubemapFace::ALL));
    assert!(r.finish_realtime_probe(0), "the back cube holds a slot");
    r.update_reflection_probes(scene, Vec3::ZERO);
    let [shown, _] = r.realtime_probes.keys(0);
    r.reflection_probes.slot(&shown, RES).expect("resident")
}

/// `update`, the prefilter a step at a time.
pub(super) fn update_in_steps(r: &mut Renderer, scene: &Scene) -> (u32, u32) {
    r.update_reflection_probes(scene, Vec3::ZERO);
    assert!(r.render_realtime_faces(scene, 0, &CubemapFace::ALL));
    let written = (0..PREFILTER_STEPS)
        .map(|step| r.filter_realtime_cube(0, step..step + 1))
        .last();
    let back = written.flatten().expect("the back cube holds a slot");
    r.realtime_probes.show(0, (back, 0, false), 0.0);
    r.update_reflection_probes(scene, Vec3::ZERO);
    let [shown, _] = r.realtime_probes.keys(0);
    r.reflection_probes.slot(&shown, RES).expect("resident")
}

pub(super) fn read_slot(r: &Renderer, (slot, shift): (u32, u32), level: u32) -> Vec<Vec<Vec3>> {
    let array = r.reflection_probes.texture();
    let size = RES >> level;
    (0..6)
        .map(|face| {
            let at = (array, level + shift, 6 * slot + face);
            if array.format() != CUBE_FORMAT {
                let bytes = read_mip_bytes(&r.device, &r.queue, at, (size, size), 8);
                return decode_face(&bytes);
            }
            // A BC6H row of blocks is as long as a row of `size` four-byte texels.
            let bytes = read_mip_bytes(&r.device, &r.queue, at, (size, size), 4);
            let blocks = &bytes[..(size * size) as usize];
            rusty_asset::lightmap_page::bc6h_texels(size, blocks)
        })
        .collect()
}
