use super::*;

/// A floor of `[x, z, width, depth]` tiles, its UVs `at` metres from its corner.
fn floor(tiles: &[[f32; 4]], at: [f32; 2]) -> (Vec<Vec3>, Vec<[f32; 2]>, Vec<u32>) {
    let (mut positions, mut uvs, mut indices) = (Vec::new(), Vec::new(), Vec::new());
    for &[x, z, w, d] in tiles {
        let first = positions.len() as u32;
        for (x, z) in [(x, z), (x, z + d), (x + w, z + d), (x + w, z)] {
            positions.push(Vec3::new(x, 0.0, z));
            uvs.push([x + at[0], z + at[1]]);
        }
        indices.extend([0, 1, 2, 0, 2, 3].map(|i| i + first));
    }
    (positions, uvs, indices)
}

fn strip_of((p, uv, i): &(Vec<Vec3>, Vec<[f32; 2]>, Vec<u32>)) -> Strip {
    strip(p, uv, i).unwrap()
}

#[track_caller]
fn wide(strip: Strip, width: f32) {
    assert!(
        (strip.width - width).abs() < 0.01,
        "{strip:?}, want {width}"
    );
}

#[test]
fn a_straight_strip_is_as_wide_as_it_is_across() {
    let across_u = strip_of(&floor(&[[0.0, 0.0, 4.0, 50.0]], [-2.0, 7.0]));
    wide(across_u, 4.0);
    assert_eq!(across_u.start, [Some(-2.0), None]);
    let across_v = strip_of(&floor(&[[0.0, 0.0, 50.0, 3.0]], [0.0, 1.0]));
    wide(across_v, 3.0);
    assert_eq!(across_v.start, [None, Some(1.0)]);
}

#[test]
fn a_strip_round_a_corner_or_a_block_is_as_wide_as_its_walk() {
    // Corners shared, so the walk is one patch.
    let corner = [
        [0.0, 0.0, 4.0, 4.0],
        [4.0, 0.0, 40.0, 4.0],
        [0.0, 4.0, 4.0, 30.0],
    ];
    wide(strip_of(&floor(&corner, [0.0, 0.0])), 4.0);
    let block = [
        [0.0, 0.0, 4.0, 4.0],
        [4.0, 0.0, 52.0, 4.0],
        [56.0, 0.0, 4.0, 4.0],
        [0.0, 4.0, 4.0, 52.0],
        [56.0, 4.0, 4.0, 52.0],
        [0.0, 56.0, 4.0, 4.0],
        [4.0, 56.0, 52.0, 4.0],
        [56.0, 56.0, 4.0, 4.0],
    ];
    let round = strip_of(&floor(&block, [5.0, 0.0]));
    wide(round, 4.0);
    assert_eq!(round.start, [Some(5.0), Some(0.0)]);
}

#[test]
fn the_largest_patch_is_the_strip_and_only_upward_faces_count() {
    let two = floor(&[[0.0, 0.0, 1.0, 5.0], [10.0, 0.0, 2.0, 40.0]], [0.0, 0.0]);
    wide(strip_of(&two), 2.0);
    let (positions, uvs, mut under) = floor(&[[0.0, 0.0, 4.0, 50.0]], [0.0, 0.0]);
    under.chunks_exact_mut(3).for_each(|t| t.swap(1, 2));
    assert_eq!(strip(&positions, &uvs, &under), None);
}

#[test]
fn no_uvs_or_broken_numbers_are_no_strip() {
    let (mut positions, uvs, indices) = floor(&[[0.0, 0.0, 4.0, 50.0]], [0.0, 0.0]);
    assert_eq!(strip(&positions, &[[0.0; 2]; 4], &indices), None);
    assert_eq!(strip(&positions, &uvs, &[]), None);
    assert_eq!(standing(&positions, &uvs, &[]), None);
    positions[0].x = f32::NAN;
    positions[2].z = f32::INFINITY;
    assert_eq!(strip(&positions, &uvs, &indices), None);
    assert_eq!(standing(&positions, &uvs, &[0, 9, 2]), None);
}

#[test]
fn a_face_stands_or_lies_and_its_uvs_have_a_scale() {
    let (positions, uvs, indices) = floor(&[[0.0, 0.0, 4.0, 5.0]], [0.0, 0.0]);
    let flat = standing(&positions, &uvs, &indices).unwrap();
    assert_eq!(flat.upright, 0.0);
    assert!((flat.uv_per_m - 1.0).abs() < 1e-4);
    let wall: Vec<Vec3> = positions
        .iter()
        .map(|p| Vec3::new(p.x, p.z, 0.0) * 2.0)
        .collect();
    let wall = standing(&wall, &uvs, &indices).unwrap();
    assert_eq!(wall.upright, 1.0);
    assert!((wall.uv_per_m - 0.5).abs() < 1e-4);
}
