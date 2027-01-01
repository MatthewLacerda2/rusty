//! What stands behind the glass nearer than its `thickness`: the ray meets it on its way through.

use glam::Vec3;

use super::super::super::custom_gpu_tests::slab;
use super::super::{ball, camera, glow};
use super::{flag, traced, Shown, NO_WALL, RED, SIDE};
use crate::Renderer;
use rusty_components::{MaterialAsset, RefractionModel};
use rusty_scene::Scene;

const THICKNESS: f32 = 0.5;
/// Under the glass: nearer than it is thick, just inside it, and past it.
const DEPTHS: [f32; 3] = [0.1, 0.3, 0.6];
const MODELS: [RefractionModel; 2] = [RefractionModel::Planar, RefractionModel::Sphere];

/// A pane that fills the view, under a green sky, a red floor `depth` behind it.
fn pool(model: RefractionModel, depth: f32) -> Scene {
    let mut scene = ball(traced(model), NO_WALL);
    let round = scene.find_entity_by_name("Ball").unwrap();
    scene.world.set_active(round, false);
    let water = MaterialAsset {
        thickness: THICKNESS,
        transmittance_color: [0.1; 3],
        ..traced(model)
    };
    let pane = (Vec3::new(0.0, 0.0, -0.01), Vec3::new(30.0, 30.0, 0.02));
    slab(&mut scene, "ball", pane, water);
    let floor = (
        Vec3::new(0.0, 0.0, -depth - 0.05),
        Vec3::new(30.0, 30.0, 0.1),
    );
    let floor = slab(&mut scene, "Floor", floor, glow(RED));
    scene.world.set_static(floor, true);
    scene
}

fn pixel(shown: &Shown, x: u32, y: u32) -> [i32; 3] {
    let i = ((y * SIDE + x) * 4) as usize;
    [0, 1, 2].map(|c| i32::from(shown.px[i + c]))
}

fn middle(r: &mut Renderer, scene: &Scene) -> [i32; 3] {
    let mut shown = Shown::new(r);
    shown.draw(r, scene, &camera());
    pixel(&shown, SIDE / 2, SIDE / 2)
}

#[test]
fn gpu_a_floor_nearer_than_the_glass_is_thick_shows_as_without_the_flag() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(SIDE, SIDE) else {
        return;
    };
    for model in MODELS {
        let mut reds = Vec::new();
        for depth in DEPTHS {
            let mut scene = pool(model, depth);
            let on = middle(&mut r, &scene);
            r.quality.ray_traced_refraction.active = false;
            let marched = middle(&mut r, &scene);
            r.quality.ray_traced_refraction.active = true;
            flag(&mut scene, false);
            let off = middle(&mut r, &scene);
            eprintln!("[refraction] {model:?} {depth}: {on:?} {marched:?} {off:?}");
            assert!(on[0] > 100 && on[1] < 80, "{model:?} {depth}: {on:?}");
            for c in 0..3 {
                // Measured on lavapipe.
                let apart = [on[c] - off[c], marched[c] - off[c]];
                assert!(apart.iter().all(|a| a.abs() <= 4), "{model:?} {depth}");
            }
            reds.push(on[0]);
        }
        assert!(reds[0] > reds[1] + 3, "absorbed by the way gone: {reds:?}");
    }
}

/// At the edge the screen's answer has faded: the ray's own.
#[test]
fn gpu_the_ray_meets_a_floor_nearer_than_the_glass_is_thick() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(SIDE, SIDE) else {
        return;
    };
    for model in MODELS {
        for depth in DEPTHS {
            let scene = pool(model, depth);
            let mut shown = Shown::new(&r);
            shown.draw(&mut r, &scene, &camera());
            assert!(shown.texels > 0);
            let edges = [(0, SIDE / 2), (SIDE - 1, SIDE / 2), (SIDE / 2, SIDE - 1)];
            let edges = edges.map(|(x, y)| pixel(&shown, x, y));
            eprintln!("[refraction] {model:?} {depth}: {edges:?}");
            let floor = |p: &[i32; 3]| p[0] > 100 && p[1] < 80;
            assert!(edges.iter().all(floor), "{model:?} {depth}: {edges:?}");
        }
    }
}

/// Seen past a post, where the screen has the post: the ray alone finds what it hides.
#[test]
fn gpu_a_thing_in_the_glass_hidden_behind_a_post_shows_where_the_bent_ray_meets_it() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(SIDE, SIDE) else {
        return;
    };
    let mut scene = pool(RefractionModel::Planar, 6.0);
    scene.materials.get_mut("ball").unwrap().transmittance_color = [1.0; 3];
    let post = (Vec3::new(2.6, 0.0, 2.5), Vec3::new(0.8, 20.0, 0.02));
    slab(&mut scene, "Post", post, glow([0.0, 0.0, 1.0]));
    // Inside the post's shadow, whose right side the bent ray turns into.
    let hidden = (Vec3::new(6.0, 0.0, -0.4), Vec3::new(0.84, 20.0, 0.02));
    let hidden = slab(&mut scene, "Hidden", hidden, glow([0.0, 1.0, 0.0]));
    scene.world.set_static(hidden, true);
    r.quality.ray_traced_refraction.trace_resolution_divisor = 1;
    let mut eye = camera();
    eye.fov = 105.0;
    let mut shown = Shown::new(&r);
    let mut greens = |r: &mut Renderer, scene: &Scene| {
        shown.draw(r, scene, &eye);
        let green = |p: &&[u8]| p[1] > 100 && p[0] < 100;
        shown.px.chunks(4).filter(green).count()
    };
    let on = greens(&mut r, &scene);
    flag(&mut scene, false);
    let off = greens(&mut r, &scene);
    eprintln!("[refraction] hidden in the glass: {on} {off}");
    assert!(on > SIDE as usize && off == 0, "{on} {off}");
}
