//! Flakes drawn as meshes: they write depth, and are drawn by a list of the live slots.

use glam::Vec3;

use super::{dust, rig, Rig};
use crate::passes::particles::gpu::record::GpuParticle;
use crate::test_gpu::ssil::{block, on};
use rusty_components::particle::ParticleEmitterComponent;
use rusty_components::{MaterialAsset, ParticleRenderMode, RenderMode};
use rusty_core::curve::Range;
use rusty_scene::create::default_post_processing;
use rusty_scene::Scene;

fn as_boxes(e: &mut ParticleEmitterComponent) {
    e.render.mode = ParticleRenderMode::Mesh;
    e.render.mesh = Some("Box".into());
}

/// The instances of the ball's last indirect draw.
fn drawn(r: &Rig) -> usize {
    let key = (r.scene.borrow().id(), r.ball);
    let (_, args) = (r.r.particle_renderer.gpu.solid_draw(key)).expect("drawn as meshes");
    let args: Vec<u32> = crate::passes::particles::gpu::forces_tests::read(&r.r, args);
    args[1] as usize
}

/// Flakes several pixels wide stand before the skin that is cut next.
#[test]
fn gpu_a_body_sheds_as_much_behind_solid_flakes_as_behind_sprites() {
    let shed = |tag: &str, solid: bool| {
        let mut e = dust(1.0);
        e.size = Range::constant(6.0);
        if solid {
            as_boxes(&mut e);
        }
        let mut r = rig(tag, e)?;
        for i in 0..=30 {
            r.frame(i as f32 / 30.0);
        }
        Some(r.count())
    };
    let (Some(sprites), Some(boxes)) = (shed("sprites", false), shed("boxes", true)) else {
        return;
    };
    assert!(sprites > 1000, "{sprites}");
    assert_eq!(boxes, sprites);
}

#[test]
fn gpu_flakes_are_drawn_in_the_frame_that_cuts_their_pixels() {
    for glass in [false, true] {
        let mut e = dust(1.0);
        as_boxes(&mut e);
        e.render.material = glass.then(|| "glass".into());
        let Some(mut r) = rig(&format!("at_once_{glass}"), e) else {
            return;
        };
        let clear = MaterialAsset {
            render_mode: RenderMode::Transparent,
            ..Default::default()
        };
        (r.scene.borrow_mut().materials).insert("glass".into(), clear);
        r.frame(0.0);
        let mut before = 0;
        for amount in [0.2, 0.35, 0.5] {
            r.frame(amount);
            let born = r.count();
            assert!(born > before + 100, "{amount}, glass {glass}: {born}");
            assert_eq!(drawn(&r), born, "{amount}, glass {glass}");
            before = born;
        }
    }
}

/// A red floor under the ball, its light passed on by SSIL and the surface cache.
fn bounced(scene: &mut Scene, on_screen: bool) {
    let red = (Vec3::new(0.0, -1.6, 1.0), Vec3::new(6.0, 0.2, 6.0));
    block(scene, "Floor", red, [1.0, 0.05, 0.05]);
    let eye = scene.add_entity("Camera".to_string());
    scene.world.set_camera(eye, Some(Default::default()));
    let mut post = default_post_processing();
    if on_screen {
        (post.ssil, post.surface_cache.active) = (on(4.0), true);
    }
    scene.world.set_post_processing(eye, Some(post));
}

#[test]
fn gpu_flakes_are_born_in_the_colour_no_screen_bounce_adds_to() {
    let light = |tag: &str, on_screen: bool| {
        let mut r = rig(tag, dust(1.0))?;
        bounced(&mut r.scene.borrow_mut(), on_screen);
        (0..6).for_each(|_| r.frame(0.0));
        r.frame(0.5);
        let sum = |p: &GpuParticle| p.color[..3].iter().sum::<f32>();
        Some(r.living().iter().map(sum).sum::<f32>())
    };
    let (Some(on), Some(off)) = (light("bounce", true), light("no_bounce", false)) else {
        return;
    };
    assert!(off > 100.0, "{off}");
    assert!((on / off - 1.0).abs() < 1e-3, "{on} beside {off}");
}
