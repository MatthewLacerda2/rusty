use glam::Vec3;

use super::shapes::{cube, row_of_boxes, seamed_plane, sphere, SEATS};
use super::{area, at, corners, counts, levelled, levels};
use crate::mesh_data::SubMesh;

#[test]
fn each_level_has_about_half_the_triangles_of_the_last_and_strays_no_less() {
    let wanted: [(_, &[usize]); 4] = [
        (sphere(), &[1152, 576, 288, 144, 72]),
        (cube(), &[1536, 768, 384, 192, 96]),
        (seamed_plane(), &[512, 256, 128, 64]),
        // At 12 triangles a box, whole boxes go.
        (row_of_boxes(), &[1920, 960, 480, 240, 120]),
    ];
    for (sub, wanted) in wanted {
        let sub = levelled(sub);
        let counts = counts(&sub);
        assert_eq!(counts.len(), wanted.len(), "{counts:?}");
        for (is, want) in counts.iter().zip(wanted) {
            assert!(is.abs_diff(*want) <= want / 50, "{counts:?}");
        }
        let (levels, vertices) = (levels(&sub), sub.vertices.len() as u32);
        assert!(levels
            .iter()
            .all(|l| l.indices.iter().all(|&i| i < vertices)));
        assert!(levels.windows(2).all(|w| w[0].error <= w[1].error));
    }
}

/// Measured here the long way: every vertex against every triangle, densely sampled.
#[test]
fn a_levels_error_is_how_far_the_full_mesh_strays_from_it() {
    let sub = levelled(sphere());
    for level in &levels(&sub)[2..] {
        let mut samples = Vec::new();
        for t in level.indices.chunks_exact(3) {
            let [a, b, c] = corners(&sub, t);
            let inside = |u: u32| (0..=16 - u).map(move |v| (u as f32 / 16.0, v as f32 / 16.0));
            samples.extend(
                (0..=16)
                    .flat_map(inside)
                    .map(|(u, v)| a + (b - a) * u + (c - a) * v),
            );
        }
        let nearest = |i: u32| {
            let to = samples.iter().map(|s| s.distance(at(&sub, i)));
            to.fold(f32::MAX, f32::min)
        };
        let strayed = (0..sub.vertices.len() as u32)
            .map(nearest)
            .fold(0.0, f32::max);
        assert!(
            level.error <= strayed + 1e-6,
            "{} over {strayed}",
            level.error
        );
        // The samples miss the nearest point by up to this.
        assert!(
            level.error > strayed - 0.004,
            "{} for {strayed}",
            level.error
        );
    }
}

#[test]
fn a_cube_keeps_its_hard_edges() {
    let sub = levelled(cube());
    for level in levels(&sub) {
        assert!(level.error < 1e-5, "{}", level.error);
        assert!((area(&sub, &level.indices) - 24.0).abs() < 1e-3);
        for t in level.indices.chunks_exact(3) {
            let [a, b, c] = corners(&sub, t);
            let faces = (b - a).cross(c - a).normalize();
            for &i in t {
                let normal = Vec3::from(sub.vertices[i as usize].normal);
                assert!(faces.dot(normal) > 0.999, "{faces} shaded as {normal}");
            }
        }
    }
}

#[test]
fn a_plane_keeps_each_side_of_its_uv_seam() {
    let sub = levelled(seamed_plane());
    for level in levels(&sub) {
        assert!((area(&sub, &level.indices) - 2.0).abs() < 1e-4, "a hole");
        for &i in &level.indices {
            let v = &sub.vertices[i as usize];
            let along = v.position[0] + if v.tex_coords[0] < 2.0 { 1.0 } else { 5.0 };
            assert!((v.tex_coords[0] - along).abs() < 1e-5);
        }
        for t in level.indices.chunks_exact(3) {
            let left = |&i: &u32| sub.vertices[i as usize].tex_coords[0] < 2.0;
            assert!(t.iter().all(left) || !t.iter().any(left), "across the seam");
        }
    }
}

/// Smooth, a box's corners are single vertices, which the simplifier may move.
#[test]
fn a_row_of_boxes_never_turns_one_into_a_spike() {
    let mut smooth = row_of_boxes();
    let places: Vec<[f32; 3]> = smooth.vertices.iter().map(|v| v.position).collect();
    let bytes = bytemuck::cast_slice(&places);
    let welded = meshopt::VertexDataAdapter::new(bytes, 12, 0).unwrap();
    let welded = meshopt::generate_position_remap(&welded);
    (smooth.indices.edit().iter_mut()).for_each(|i| *i = welded[*i as usize]);
    for sub in [levelled(row_of_boxes()), levelled(smooth)] {
        assert!(levels(&sub).len() >= 4);
        for level in levels(&sub) {
            let seats: Vec<f32> = (0..SEATS)
                .map(|seat| seat_area(&sub, &level.indices, seat))
                .collect();
            let whole_or_gone = |a: &f32| *a == 0.0 || *a > 1.0;
            assert!(seats.iter().all(whole_or_gone), "of 1.5 m²: {seats:?}");
        }
    }
}

fn seat_area(sub: &SubMesh, triangles: &[u32], seat: usize) -> f32 {
    let here = |t: &&[u32]| (at(sub, t[0]).x - seat as f32).abs() < 0.3;
    let own: Vec<u32> = (triangles.chunks_exact(3).filter(here))
        .flatten()
        .copied()
        .collect();
    area(sub, &own)
}
