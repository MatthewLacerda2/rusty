use glam::{Vec2, Vec3, Vec4};

use super::*;

/// `octahedral` of `forward/vertex.wgsl`.
fn normal_of(word: u32) -> Vec3 {
    let axis = |bits: u32| f32::from(bits as u16 as i16) / f32::from(i16::MAX);
    let e = Vec2::new(axis(word), axis(word >> 16));
    let z = 1.0 - e.x.abs() - e.y.abs();
    let fold = (-z).max(0.0);
    let to = |c: f32| c - if c >= 0.0 { fold } else { -fold };
    Vec3::new(to(e.x), to(e.y), z).normalize()
}

/// `unpacked`'s tangent.
fn tangent_of(word: u32) -> Vec4 {
    let axis = |shift: u32| (word >> shift & 1023) as f32 / 511.0 - 1.0;
    let hand = if word >> 30 > 1 { 1.0 } else { -1.0 };
    let along = Vec3::new(axis(0), axis(10), axis(20));
    along.normalize().extend(hand)
}

/// Every axis, every corner and a spread between.
pub(in crate::gpu::mesh) fn directions() -> Vec<Vec3> {
    let steps = [-1.0f32, -0.37, 0.0, 0.002, 0.61, 1.0];
    let all = steps
        .iter()
        .flat_map(|&x| steps.iter().map(move |&y| (x, y)));
    let all = all.flat_map(|(x, y)| steps.iter().map(move |&z| Vec3::new(x, y, z)));
    all.filter_map(Vec3::try_normalize).collect()
}

fn surface(v: Vertex) -> [u32; 7] {
    let packed = vertices(&[v]);
    assert_eq!(packed.len(), 10, "40 bytes a static vertex");
    packed[3..].try_into().unwrap()
}

#[test]
fn normals_and_tangents_come_back_within_their_steps_and_axes_exactly() {
    for d in directions() {
        for hand in [1.0, -1.0] {
            let mut v = Vertex::new(Vec3::ZERO, d, [0.0; 2]);
            v.tangent = d.extend(hand).to_array();
            let words = surface(v);
            let (n, t) = (normal_of(words[0]), tangent_of(words[1]));
            assert!(n.distance(d) < 1e-4, "{d} came back {n}");
            assert!(t.truncate().distance(d) < 2.5e-3, "{d} came back {t}");
            assert_eq!(t.w, hand, "{d}");
            if d.abs().max_element() == 1.0 {
                assert_eq!((n, t.truncate()), (d, d), "an axis is exact");
            }
        }
    }
}

#[test]
fn a_direction_that_is_none_packs_as_a_whole_one() {
    for bad in [Vec3::ZERO, Vec3::NAN, Vec3::INFINITY] {
        let mut v = Vertex::new(Vec3::ZERO, bad, [0.0; 2]);
        v.tangent = bad.extend(f32::NAN).to_array();
        let words = surface(v);
        assert_eq!(normal_of(words[0]), Vec3::Z);
        assert_eq!(tangent_of(words[1]), Vec3::X.extend(1.0));
    }
}

#[test]
fn positions_lead_and_floats_and_colours_keep_every_bit() {
    let at = [Vec3::new(1.1, -2e6, 3e-9), Vec3::new(4.0, 5.0, 6.0)];
    let vertex = |p| {
        let v = Vertex::new(p, Vec3::Y, [17.3, -4.0]).with_lightmap_uv([-0.25, 1.75]);
        v.with_color([1, 2, 254, 255])
    };
    let packed = vertices(&at.map(vertex));
    let bits = |f: [f32; 3]| f.map(f32::to_bits);
    assert_eq!(packed[..3], bits(at[0].to_array()));
    assert_eq!(packed[3..6], bits(at[1].to_array()));
    for surface in [&packed[6..13], &packed[13..20]] {
        let floats = [17.3f32, -4.0, -0.25, 1.75].map(f32::to_bits);
        assert_eq!(surface[2..6], floats, "a lightmap UV past 0..1 too");
        assert_eq!(surface[6].to_le_bytes(), [1, 2, 254, 255]);
    }
}

#[test]
fn weights_keep_their_sum_and_come_back_within_a_step() {
    let third = 1.0 / 3.0;
    for w in [
        [1.0, 0.0, 0.0, 0.0],
        [0.5, 0.5, 0.0, 0.0],
        [third, third, third, 0.0],
        [0.25; 4],
        [0.7, 0.2, 0.09, 0.01],
        [1e-6, 0.999_999, 0.0, 0.0],
    ] {
        let packed = weights(w);
        let sum: u32 = packed.iter().map(|&p| u32::from(p)).sum();
        assert_eq!(sum, 65535, "{w:?}");
        for (p, w) in packed.iter().zip(w) {
            assert!((f32::from(*p) / 65535.0 - w).abs() < 3.0 / 65535.0);
        }
    }
    assert_eq!(weights([0.0; 4]), [0; 4], "no weight stays unposed");
}

#[test]
fn only_a_mesh_with_joints_has_rows_and_they_hold_every_joint() {
    let plain = Vertex::new(Vec3::ZERO, Vec3::Y, [0.0; 2]);
    assert_eq!(skins(&[plain, plain]), None);
    let posed = plain.with_skin([7, 300, 65535, 1], [0.0, 1.0, 0.0, 0.0]);
    let rows = skins(&[plain, posed]).expect("one vertex is posed");
    assert_eq!(rows.len(), 2, "a row a vertex, by its index");
    assert_eq!(rows[0], [0, 0, 65535, 0]);
    assert_eq!(rows[1], [7 | 300 << 16, 65535 | 1 << 16, 65535 << 16, 0]);
}

#[test]
fn the_layouts_strides_cover_their_attributes() {
    let bytes = |attributes: &[wgpu::VertexAttribute]| {
        let ends = attributes.iter().map(|a| a.offset + a.format.size());
        ends.max().unwrap()
    };
    assert_eq!(bytes(&POSITION), POSITION_BYTES);
    assert_eq!(bytes(&SURFACE), SURFACE_BYTES);
}

#[test]
fn gpu_a_static_vertex_takes_40_bytes_and_a_skinned_one_56() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(8, 8) else {
        return;
    };
    let (vertices, indices) = super::super::gpu_tests::post();
    let plain: Vec<Vertex> = (vertices.iter())
        .map(|v| v.with_skin([0; 4], [1.0, 0.0, 0.0, 0.0]))
        .collect();
    let of_indices = 4 * indices.len() as u64;
    for (name, vertices, each) in [("Plain", plain, 40), ("Rigged", vertices, 56)] {
        let id = crate::MeshId(name.into());
        r.update_gpu_mesh(id.clone(), Default::default(), &vertices, &indices);
        let (mesh, count) = (&r.gpu_meshes[&id], vertices.len() as u64);
        assert_eq!(mesh.bytes(), each * count + of_indices, "{name}");
        assert_eq!(mesh.skin_base() != 0, each == 56, "{name}");
    }
}
