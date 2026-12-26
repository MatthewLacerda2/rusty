//! A wall of windows set back in it, whose darker panes lie within a patch of its face.

use super::*;

/// 1.2 m wide and 1.5 high, 0.25 deep, 2.9 m apart: each lies elsewhere in the cells.
fn windows() -> Scene {
    let mut scene = empty(0.3);
    let mut wall = |name: &str, lo, hi, colour| {
        solid(&mut scene, name, lo, hi, colour);
    };
    wall("ground", [-20.0, -0.2, -20.0], [20.0, 0.0, 20.0], WHITE);
    let panes = ([-20.0, 0.0, -10.6], [20.0, 6.0, -10.25]);
    wall("panes", panes.0, panes.1, [0.1; 3]);
    wall("low", [-20.0, 0.0, -10.25], [20.0, 1.2, -10.0], WHITE);
    wall("high", [-20.0, 2.7, -10.25], [20.0, 6.0, -10.0], WHITE);
    for i in -6..=6 {
        let x = i as f32 * 2.9;
        let lo = [x - 0.85, 1.2, -10.25];
        wall(&format!("pier {i}"), lo, [x + 0.85, 2.7, -10.0], WHITE);
    }
    scene
}

#[test]
fn gpu_a_flat_wall_is_lit_evenly_beside_its_windows() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut scene = windows();
    for away in [6.0, 20.0, 45.0, 90.0] {
        let cam = at(&mut scene, Vec3::new(0.0, 2.0, -10.0), away);
        let mut view = wide(&r);
        frames(&mut r, &mut view, &scene, &cam, 2 * SETTLED);
        let row = (-8..=8).flat_map(|i| {
            let x = i as f32 * 0.35;
            // Under the windows, over them, and between two of them.
            let between = (x.abs() < 0.75).then_some(2.0);
            [Some(1.05), Some(2.85), between].map(|y| y.map(|y| (x, y)))
        });
        let row: Vec<f32> = (row.flatten())
            .map(|(x, y)| lit(&r, &view, &cam, Vec3::new(x, y, -10.0)))
            .collect();
        let mean = row.iter().sum::<f32>() / row.len() as f32;
        let off = (row.iter().map(|l| (l / mean - 1.0).abs())).fold(0.0, f32::max);
        eprintln!("[surface cache] {away} m off: the wall is {mean}, at most {off} off");
        assert!(mean > 0.1 && off < 0.035, "{away} m: {off} off {mean}");
        // The pane shows its own, darker.
        let pane = lit(&r, &view, &cam, Vec3::new(1.45, 2.0, -10.25));
        assert!(pane < 0.93 * mean, "{away} m: {pane} of {mean}");
    }
}
