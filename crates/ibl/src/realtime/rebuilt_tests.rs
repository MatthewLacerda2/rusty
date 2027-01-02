//! A realtime cube follows its probe when the array is rebuilt.

use glam::Vec3;

use crate::cubemap::read_cube_shape;
use crate::fixture::{cube_file, Stage};
use crate::upload::{block_extent, load, upload_tests::chained_cube};
use rusty_gpu::readback::read_mip_bytes;
use rusty_scene::Scene;

/// Texels.
const RES: u32 = 32;
/// Baked probes to add, and their cubes' size: more slots, then a larger face.
const REBUILDS: [(usize, u32); 2] = [(6, RES), (1, RES * 2)];

fn add_baked(scene: &mut Scene, (count, size): (usize, u32)) {
    let set = &mut scene.reflection_probes;
    for n in 0..count {
        let i = set.add(Vec3::X * n as f32, Vec3::ONE);
        let name = format!("carry_{count}_{size}_{n}.ktx2");
        set.set_cubemap(i, cube_file(&name, size, 1));
    }
}

fn array(r: &Stage) -> (u32, u32) {
    let probes = &r.reflection_probes;
    (probes.face(), probes.texture().depth_or_array_layers())
}

/// Every mip and face of the cube at `key`, as the array holds it.
fn held(r: &Stage, key: &str, mips: u32) -> Vec<Vec<u8>> {
    let (slot, shift) = r.reflection_probes.slot(key, RES).expect("resident");
    let array = r.reflection_probes.texture();
    let format = array.format();
    let (edge, block) = (
        format.block_dimensions().0,
        format.block_copy_size(None).unwrap(),
    );
    let mip_faces = (0..mips).flat_map(|level| (0..6).map(move |face| (level, face)));
    mip_faces
        .map(|(level, face)| {
            let size = block_extent(format, (RES >> level).max(1));
            let at = (array, level + shift, 6 * slot + face);
            // A row of blocks is as long as a row of `size` texels of `block / edge` bytes.
            let bytes = read_mip_bytes(
                &r.on.gpu.device,
                &r.on.gpu.queue,
                at,
                (size, size),
                block / edge,
            );
            bytes[..((size / edge).pow(2) * block) as usize].to_vec()
        })
        .collect()
}

/// The cube is uploaded, not captured, so lavapipe compiles no encoder for it.
#[test]
fn gpu_a_rebuilt_array_keeps_a_bc6h_realtime_cube_to_its_smallest_mip() {
    let path = chained_cube("rebuilt_bc6h.ktx2", RES);
    let shape = read_cube_shape(&path).unwrap();
    for added in REBUILDS {
        let Some(mut r) = Stage::compressed() else {
            return;
        };
        let mut scene = Scene::new();
        let i = scene.reflection_probes.add(Vec3::ZERO, Vec3::splat(5.0));
        (scene.reflection_probes).edit(i, |p| p.resolution = Some(RES));
        r.realtime_probes
            .set(&[(0, scene.reflection_probes.probes[0].id.get())]);
        r.update_reflection_probes(&scene, Vec3::ZERO);
        let [key, _] = r.realtime_probes.keys(0);
        assert_eq!(r.realtime_probes.shape(&key), Some(shape));
        let (slot, shift) = r.reflection_probes.slot(&key, RES).expect("resident");
        let asked = (shape, r.reflection_probes.format());
        let cube = load(r.on.ibl(), &path, asked).unwrap();
        (r.reflection_probes).fill(
            &r.on.gpu.device,
            &r.on.gpu.queue,
            &[(cube, slot as usize, shift)],
        );
        let (before, was) = (held(&r, &key, shape.mips), array(&r));
        assert_ne!(before[0], before[before.len() - 1], "each mip its own");

        add_baked(&mut scene, added);
        r.update_reflection_probes(&scene, Vec3::ZERO);
        assert_ne!(array(&r), was, "the array was rebuilt");
        assert!(held(&r, &key, shape.mips) == before, "{added:?}");
    }
}
