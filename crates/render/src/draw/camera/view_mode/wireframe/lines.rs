use super::fixture::{frame, quad, Frame, RES};
use glam::Vec3;

/// The box the white pixels span: `(min_x, min_y, max_x, max_y)`.
fn bounds(f: &Frame) -> (u32, u32, u32, u32) {
    let w = f.whites();
    let x = w.iter().map(|p| p.0);
    let y = w.iter().map(|p| p.1);
    (
        x.clone().min().unwrap(),
        y.clone().min().unwrap(),
        x.max().unwrap(),
        y.max().unwrap(),
    )
}

/// How many white pixels each row strictly inside the quad's box holds.
fn inside_rows(f: &Frame) -> Vec<usize> {
    let (x0, y0, x1, y1) = bounds(f);
    (y0 + 1..y1)
        .map(|y| (x0 + 1..x1).filter(|&x| f.white(x, y)).count())
        .collect()
}

fn lines_of(depth: f32, size: f32) -> Option<Frame> {
    let mut r = crate::test_gpu::headless_or_skip(RES, RES)?;
    let (mut scene, cam) = quad(depth, size);
    Some(frame(&mut r, &mut scene, Some(cam), "Wireframe"))
}

#[test]
fn gpu_a_quads_diagonal_and_edges_are_lined_and_its_inside_is_not() {
    let Some(f) = lines_of(3.0, 0.1) else {
        return;
    };
    let (x0, y0, x1, y1) = bounds(&f);
    assert!(
        x1 - x0 > 20 && y1 - y0 > 20,
        "the quad spans the view: {x0},{y0} {x1},{y1}"
    );
    for x in x0..=x1 {
        assert!(
            f.white(x, y0) && f.white(x, y1),
            "top and bottom edges at x={x}"
        );
    }
    for y in y0..=y1 {
        assert!(
            f.white(x0, y) && f.white(x1, y),
            "left and right edges at y={y}"
        );
    }
    // Inside, one pixel per row: the diagonal, and nothing else.
    let rows = inside_rows(&f);
    assert!(rows.iter().all(|&n| n <= 1), "{rows:?}");
    assert!(
        rows.iter().filter(|&&n| n == 1).count() + 2 >= rows.len(),
        "{rows:?}"
    );
    // Both triangles' insides, off the diagonal, are the surface's black.
    let (cx, cy) = ((x0 + x1) / 2, (y0 + y1) / 2);
    assert_eq!(f.px(cx - 6, cy + 6), [0, 0, 0]);
    assert_eq!(f.px(cx + 6, cy - 6), [0, 0, 0]);
    assert_eq!(f.px(0, 0), [0, 0, 0], "the background is black");
}

#[test]
fn gpu_the_line_is_as_wide_at_2_m_as_at_20_m() {
    let (Some(near), Some(far)) = (
        lines_of(2.0, 0.1 * 2.0 / 3.0),
        lines_of(20.0, 0.1 * 20.0 / 3.0),
    ) else {
        return;
    };
    let (n, f) = (bounds(&near), bounds(&far));
    for (a, b) in [(n.0, f.0), (n.1, f.1), (n.2, f.2), (n.3, f.3)] {
        assert!(
            a.abs_diff(b) <= 1,
            "the same quad on screen: {n:?} vs {f:?}"
        );
    }
    for frame in [&near, &far] {
        assert!(inside_rows(frame).iter().all(|&c| c <= 1), "one pixel wide");
    }
}

#[test]
fn gpu_a_hidden_face_draws_no_lines() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let (mut scene, cam) = quad(3.0, 0.1);
    let alone = frame(&mut r, &mut scene, Some(cam), "Wireframe");
    // A smaller quad right behind it: wholly hidden by the first.
    let (mut both, cam) = quad(3.0, 0.1);
    let behind = rusty_scene::create::create_entity(
        &mut both,
        "Behind",
        Some(rusty_scene::create::Primitive::Plane),
    );
    {
        let mut t = both.world.transform_mut(behind).unwrap();
        t.position = Vec3::new(0.0, 0.0, -3.5);
        t.rotation = glam::Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
        t.scale = Vec3::splat(0.05);
    }
    let hidden = frame(&mut r, &mut both, Some(cam), "Wireframe");
    assert!(alone == hidden, "the hidden quad's lines would show");
}
