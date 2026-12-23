use super::sheet::{fit, MAX_SIDE};
use super::*;

fn grey(v: f32) -> Drawn {
    [Vec3::splat(v), Vec3::splat(v)]
}

/// Six samples of side 3, each its own number, after a triangle of one.
#[test]
fn a_point_reads_the_sample_it_lies_in() {
    let drawn: Vec<Drawn> = (0..7).map(|n| grey(n as f32)).collect();
    let paint = Paint::of(&[1, 3], &drawn);
    let at = |u: f32, v: f32| paint.emission(1, u, v).x;
    let third = |i: f32| (i + 0.3) / 3.0;
    let rows = [
        (0.0, 0.0),
        (1.0, 0.0),
        (2.0, 0.0),
        (0.0, 1.0),
        (1.0, 1.0),
        (0.0, 2.0),
    ];
    for (n, (i, j)) in rows.into_iter().enumerate() {
        assert_eq!(at(third(i), third(j)), n as f32 + 1.0, "{i} {j}");
    }
    let corners = [at(0.0, 0.0), at(1.0, 0.0), at(0.0, 1.0)];
    assert_eq!(corners, [1.0, 3.0, 6.0], "the corners stay inside");
    assert_eq!(paint.emission(0, 0.5, 0.5).x, 0.0);
}

#[test]
fn colours_keep_through_their_encoding() {
    for c in [
        Vec3::new(1.0, 0.5, 0.0),
        Vec3::new(700.0, 3.0, 0.25),
        Vec3::splat(1.999),
    ] {
        let back = from_rgb9e5(rgb9e5(c));
        let off = (back - c).abs().max_element();
        assert!(off <= c.max_element() / 511.0, "{c} {back}");
    }
    assert_eq!(from_rgb9e5(rgb9e5(Vec3::splat(1e9))), Vec3::splat(65408.0));
    assert_eq!(
        from_rgb9e5(rgb9e5(Vec3::new(f32::NAN, -1.0, 2.0))),
        Vec3::Z * 2.0
    );
    assert_eq!(from_rgb9e5(rgb9e5(Vec3::splat(1e-30))), Vec3::ZERO);
    let c = Vec3::new(0.2, 0.6, 1.0);
    assert!((from_rgba8(rgba8(c)) - c).abs().max_element() < 1e-6);
}

/// Side 2: three samples on or below the third edge, the first whole and the others halves.
#[test]
fn an_average_weighs_samples_and_triangles_by_their_area() {
    let paint = Paint::of(&[2, 1], &[grey(1.0), grey(0.0), grey(0.0), grey(1.0)]);
    let [albedo, emission] = paint.average([3.0, 1.0].into_iter());
    assert_eq!((albedo.x, emission.x), (0.625, 0.625));
    let [_, none] = paint.average([0.0, f32::NAN].into_iter());
    assert_eq!(none, Vec3::ZERO, "a mesh of no area");
}

#[test]
fn sheets_past_the_budget_take_fewer_samples_and_never_none() {
    let sheet = |sides: Vec<u32>| Sheet {
        entity: 1,
        slot: 0,
        corners: Vec::new(),
        sides,
    };
    let mut sheets = [sheet(vec![MAX_SIDE; 4]), sheet(vec![1; 100])];
    let whole = sheets.clone().map(|s| s.sides);
    fit(&mut sheets, 1 << 20);
    assert_eq!(sheets.clone().map(|s| s.sides), whole, "all fit");
    fit(&mut sheets, 10_000);
    let count: usize = sheets.iter().map(Sheet::sample_count).sum();
    assert!((9_000..=10_100).contains(&count), "{count}");
    assert!(sheets[1].sides.iter().all(|&s| s == 1));
}
