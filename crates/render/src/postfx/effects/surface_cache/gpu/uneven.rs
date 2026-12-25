//! The main light put out where most of what a patch gets comes from what is far dimmer than the
//! brightest thing it sees.

use super::change::held;
use super::light::LIT;
use super::*;

/// A wall of dim paint with a few bright boards, lit by the sun, under a little ambient.
fn boarded() -> (Scene, u32) {
    let (mut scene, sun) = walled();
    scene.ambient_color = Vec3::splat(0.02);
    scene.materials.get_mut("wall").unwrap().base_color = [0.25; 3];
    for i in 0..4 {
        let board = (
            Vec3::new(i as f32 * 1.5 - 2.25, 1.5, -5.88),
            Vec3::new(0.2, 3.0, 0.1),
        );
        ssil::block(&mut scene, &format!("board {i}"), board, [0.9; 3]);
    }
    (scene, sun)
}

/// The share of what goes that is still shown 30 frames after the sun is put out.
fn left_of_the_sun(r: &mut Renderer, (mut scene, sun): (Scene, u32), lamps: bool) -> f32 {
    let mut view = ssil::view(r);
    let glow = |scene: &mut Scene, of: f32| {
        for i in 0..4 {
            let board = scene.materials.get_mut(&format!("board {i}")).unwrap();
            board.emissive = [of; 3];
        }
    };
    if lamps {
        glow(&mut scene, 8.0);
        frames(r, &mut view, &scene, &above(), 4 * SETTLED);
        glow(&mut scene, 0.0);
        frames(r, &mut view, &scene, &above(), 60);
    } else {
        frames(r, &mut view, &scene, &above(), 4 * SETTLED);
    }
    let lit = |r: &Renderer, view: &RenderView| {
        let all = held(r, view, LIT);
        assert!(all.len() >= 8);
        all.iter().map(|(_, l)| l.x).sum::<f32>()
    };
    let before = lit(r, &view);
    scene.world.set_light(sun, None);
    frames(r, &mut view, &scene, &above(), 30);
    let now = lit(r, &view);
    frames(r, &mut view, &scene, &above(), 600);
    let truth = lit(r, &view);
    assert!(before > 4.0 * truth && truth > 0.0, "{before} to {truth}");
    (now - truth) / (before - truth)
}

#[test]
fn gpu_the_sun_put_out_over_uneven_surroundings_is_gone_in_half_a_second() {
    let Some(mut r) = renderer() else {
        return;
    };
    for lamps in [false, true] {
        let left = left_of_the_sun(&mut r, boarded(), lamps);
        eprintln!("[surface cache] uneven, lamps out before {lamps}: {left} left at 30 frames");
        assert!(left < 0.08, "lamps {lamps}: {left}");
    }
}
