use glam::Vec3;

use super::gpu_tests::{offscreen, shot, words, H, W};
use rusty_lighting::occlusion::test_level::block;
use rusty_scene::{Camera, Scene};

const ROWS: u32 = 50;
const COLUMNS: u32 = 80;
/// The wall's least x.
const WALL: f32 = -12.0;

/// One batch: a wall, and small boxes in one plane behind it, given left and right of its edge
/// by turns. It hides every left one and no right one.
fn crowd() -> Scene {
    let mut scene = Scene::new();
    scene.skybox_path = String::new();
    let (lo, hi) = (Vec3::new(WALL, -6.0, -0.2), Vec3::new(0.0, 8.0, 0.2));
    block(&mut scene, "Wall", lo, hi);
    for i in 0..ROWS * COLUMNS {
        let side = if i % 2 == 0 { -1.0 } else { 1.0 };
        let x = side * (1.0 + (i / 2 % (COLUMNS / 2)) as f32 * 0.1);
        let at = Vec3::new(x, (i / COLUMNS) as f32 * 0.1 - 1.5, -5.0);
        block(&mut scene, "Box", at, at + Vec3::splat(0.05));
    }
    scene
}

#[test]
fn gpu_one_batch_of_thousands_draws_exactly_its_visible_ones_in_the_order_given() {
    let Some(mut r) = crate::test_gpu::culling::culling_or_skip(W, H) else {
        return;
    };
    let scene = crowd();
    let cam = Camera::new(Vec3::new(0.0, 1.0, 8.0), -90.0, 0.0);
    let mut view = offscreen(&r);
    for frame in 0..3 {
        shot(&mut r, &mut view, &scene, &cam);
        let cull = &view.hiz.cameras[0];
        let args = words(&r, cull.final_args());
        assert_eq!(cull.drawn_batches, 1, "one mesh and material");
        let drawn = args[1] as usize;
        let kept = words(&r, cull.kept[1].buffer());
        let kept = kept.chunks_exact(4).take(drawn);
        let kept: Vec<_> = kept.map(|i| i[0]).collect();
        // A bounds' `[0]` is its least x.
        let slots = cull.tables.slots.iter();
        let given: Vec<_> = slots.zip(&cull.tables.bounds).collect();
        assert_eq!(given.len() as u32, 1 + ROWS * COLUMNS, "all are in view");
        let turns = given.windows(2).filter(|w| w[0].1[0] * w[1].1[0] < 0.0);
        assert!(turns.count() > 1000, "hidden and visible ones interleave");
        let shows = |b: &[f32; 8]| b[0] > 0.0 || b[0] == WALL;
        let visible = given.iter().filter(|(_, b)| shows(b));
        let visible: Vec<_> = visible.map(|(&slot, _)| slot).collect();
        assert!(kept == visible, "frame {frame}: {drawn} kept, not in order");
    }
}
