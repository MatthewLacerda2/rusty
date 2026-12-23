use super::*;

/// `n` × `n` quads over 1 m², raised by `height`.
fn sheet(n: u32, height: impl Fn(f32, f32) -> f32) -> (Vec<[f32; 3]>, Vec<u32>) {
    let at = |i: u32| i as f32 / n as f32;
    let positions = (0..=n)
        .flat_map(|z| (0..=n).map(move |x| (x, z)))
        .map(|(x, z)| [at(x), height(at(x), at(z)), at(z)])
        .collect();
    let row = n + 1;
    let quad = |(x, z)| {
        let a = z * row + x;
        [a, a + row, a + 1, a + 1, a + row, a + row + 1]
    };
    let cells = (0..n).flat_map(|z| (0..n).map(move |x| (x, z)));
    (positions, cells.flat_map(quad).collect())
}

#[test]
fn a_flat_sheet_comes_down_to_its_two_triangles() {
    let (positions, indices) = sheet(16, |_, _| 0.0);
    let out = simplify(&positions, &indices, 2);
    assert_eq!(out.len() / 3, 2);
}

/// Its peak and its pit are single vertices, which a simplifier flattens first.
#[test]
fn a_hill_comes_near_the_count_and_keeps_its_bounds() {
    let spike = |x: f32, z: f32| match (x, z) {
        (0.25, 0.25) => 0.9,
        (0.75, 0.5) => -0.4,
        _ => (x * 9.0).sin() * (z * 9.0).sin() * 0.1,
    };
    let (positions, indices) = sheet(16, spike);
    let out = simplify(&positions, &indices, 24);
    assert!((1..=48).contains(&(out.len() / 3)), "{}", out.len() / 3);
    assert_eq!(bounds(&positions, &out), bounds(&positions, &indices));
}

#[test]
fn a_mesh_it_cannot_read_comes_back_as_it_was() {
    let (mut positions, mut indices) = sheet(4, |_, _| 0.0);
    positions[3][1] = f32::NAN;
    assert_eq!(simplify(&positions, &indices, 2), indices);
    positions[3][1] = 0.0;
    indices[5] = 999;
    assert_eq!(simplify(&positions, &indices, 2), indices);
    assert!(simplify(&[], &[], 2).is_empty());
}
