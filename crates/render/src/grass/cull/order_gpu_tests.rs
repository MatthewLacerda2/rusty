use glam::Vec3;

use super::gpu_tests::settled;
use crate::grass::gpu_fixture::{meadow, walker};
use crate::motion::gpu_fixture::{H, W};
use crate::passes::hiz::words;
use crate::test_gpu::headless_or_skip;

/// `(first, how many)` a drawn cell, and the clumps' feet.
fn kept(r: &crate::Renderer, view: &crate::RenderView, cells: usize) -> Vec<Vec<Vec3>> {
    let cam = &view.grass[0];
    let feet = words(r, cam.kept.buffer());
    let foot = |i: u32| {
        let at = i as usize * 8;
        Vec3::from_array([0, 1, 2].map(|k| f32::from_bits(feet[at + k])))
    };
    let args = words(r, cam.args.buffer());
    let drawn = args.chunks_exact(5).take(cells);
    drawn
        .map(|a| (a[4]..a[4] + a[1]).map(foot).collect())
        .collect()
}

#[test]
fn gpu_a_cell_keeps_each_clump_once_the_nearest_first() {
    let Some(mut r) = headless_or_skip(W, H) else {
        return;
    };
    // Over a chunk of 256 a cell.
    let (scene, _) = meadow(20.0);
    let cam = walker();
    let (_, n, view) = settled(&mut r, &scene, &cam);
    let cells = kept(&r, &view, n.draw_calls as usize - 1);
    let all: Vec<Vec3> = cells.concat();
    assert_eq!(all.len() as u32, n.grass_clumps);
    let mut once: Vec<_> = all.iter().map(|f| f.to_array().map(f32::to_bits)).collect();
    once.sort_unstable();
    once.dedup();
    assert_eq!(once.len(), all.len(), "none twice");
    let big = cells.iter().filter(|c| c.len() > 256);
    let mut seen = 0;
    for cell in big {
        seen += 1;
        let away: Vec<f32> = cell.iter().map(|f| f.distance(cam.position)).collect();
        // A quarter of the 8 m square's diagonal, and a little for its height.
        let mut farthest = 0.0f32;
        for (i, d) in away.iter().enumerate() {
            assert!(farthest - d < 3.2, "clump {i}: {d} m after {farthest} m");
            farthest = farthest.max(*d);
        }
        let mean = |part: &[f32]| part.iter().sum::<f32>() / part.len() as f32;
        let quarter = away.len() / 4;
        let (first, last) = (mean(&away[..quarter]), mean(&away[3 * quarter..]));
        assert!(first + 1.5 < last, "{first} m, then {last} m");
    }
    assert!(seen > 0, "a cell of many clumps");
}
