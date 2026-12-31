use glam::Vec3;

use super::super::gpu_tests::{bakes, half};
use crate::readback::{read_mip_bytes, read_texture_bytes};
use crate::{RenderView, Renderer, OFFSCREEN_FORMAT};
use rusty_scene::Scene;
use rusty_test_support::panorama::fixture;

const SIDE: u32 = 16;

struct Rig {
    r: Renderer,
    view: RenderView,
    scene: Scene,
}

fn sky(name: &str, rgb: [u8; 3]) -> String {
    fixture(name, rgb, rgb, 0)
}

fn rig(path: &str) -> Option<Rig> {
    let r = crate::test_gpu::headless_or_skip(SIDE, SIDE)?;
    let view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, SIDE, SIDE);
    let mut scene = Scene::new();
    scene.skybox_path = path.to_string();
    Some(Rig { r, view, scene })
}

impl Rig {
    fn bakes(&mut self) -> u32 {
        bakes(&mut self.r, &mut self.view, &self.scene)
    }

    fn sky(&mut self) -> Vec3 {
        self.bakes();
        let r = &self.r;
        let hdr = &self.view.post_fx.scene_hdr.texture;
        centre(
            &read_texture_bytes(&r.device, &r.queue, hdr, (SIDE, SIDE), 8),
            SIDE,
        )
    }

    /// The sky drawn at the frame's middle and the level-`mip` reflection ahead.
    fn seen(&mut self, mip: u32) -> [Vec3; 2] {
        let drawn = self.sky();
        let r = &self.r;
        let cube = r.sky_fade.cube.as_ref().filter(|_| r.sky_fade.drawn);
        let own = r.sky_reflection.panorama.as_ref();
        let cube = cube.unwrap_or_else(|| &own.expect("a panorama").cube);
        let size = super::super::SKY_FACE >> mip;
        let level = (&cube.texture, mip, 5);
        let face = read_mip_bytes(&r.device, &r.queue, level, (size, size), 8);
        [drawn, centre(&face, size)]
    }

    fn fade(&mut self, path: &str) {
        self.scene.begin_sky_fade(path, 1.0);
        self.scene.sky_loaded(true);
    }
}

fn centre(bytes: &[u8], side: u32) -> Vec3 {
    let at = ((side / 2 * side + side / 2) * 8) as usize;
    let c = |i: usize| {
        half(u16::from_le_bytes([
            bytes[at + 2 * i],
            bytes[at + 2 * i + 1],
        ]))
    };
    Vec3::new(c(0), c(1), c(2))
}

/// Half floats round at 1 in 1024; measured on lavapipe: 0.001 at most.
fn near(a: Vec3, b: Vec3) -> bool {
    (a - b).abs().max_element() < 0.004
}

#[test]
fn gpu_halfway_the_sky_and_its_reflections_are_the_mean_of_the_two() {
    let Some(mut rig) = rig(&sky("mix_a.png", [230, 40, 40])) else {
        return;
    };
    let b = sky("mix_b.png", [40, 40, 230]);
    rig.scene.skybox.exposure = 2.0;
    for mip in [0, 3] {
        rig.scene.skybox_path = sky("mix_a.png", [230, 40, 40]);
        rig.scene.skybox.exposure = 2.0;
        rig.scene.end_sky_fade();
        let old = rig.seen(mip);
        rig.fade(&b);
        rig.scene.skybox.exposure = 0.5;
        let start = rig.seen(mip);
        rig.scene.tick_sky_fade(0.5);
        let mid = rig.seen(mip);
        rig.scene.tick_sky_fade(0.5);
        let new = rig.seen(mip);
        for i in 0..2 {
            eprintln!("[fade] {i}: {:?} {:?} {:?}", old[i], mid[i], new[i]);
            assert!(near(start[i], old[i]), "no jump: {:?}", start[i]);
            assert!(near(mid[i], (old[i] + new[i]) * 0.5), "{:?}", mid[i]);
            assert!(old[i].x > 1.5 * mid[i].x && mid[i].x > 1.5 * new[i].x);
        }
    }
}

#[test]
fn gpu_a_call_during_a_fade_does_not_jump_even_unseen() {
    let Some(mut rig) = rig(&sky("jump_a.png", [230, 40, 40])) else {
        return;
    };
    let (b, c) = (
        sky("jump_b.png", [40, 40, 230]),
        sky("jump_c.png", [40, 230, 40]),
    );
    rig.fade(&b);
    rig.scene.tick_sky_fade(0.3);
    let before = rig.seen(0);
    rig.fade(&c);
    let after = rig.seen(0);
    assert!(near(before[0], after[0]), "{before:?} {after:?}");
    assert!(near(before[1], after[1]), "{before:?} {after:?}");
    rig.scene.tick_sky_fade(0.5);
    let on = rig.seen(0);
    // A renderer that drew none of it before draws the same.
    let scene = std::mem::take(&mut rig.scene);
    drop(rig);
    let mut fresh = self::rig("").expect("rendered once");
    fresh.scene = scene;
    let fresh = fresh.seen(0);
    assert!(near(on[0], fresh[0]) && near(on[1], fresh[1]));
}

#[test]
fn gpu_a_fade_bakes_each_sky_once_and_leaves_only_the_new_one_resident() {
    let a = sky("held_a.png", [230, 40, 40]);
    let Some(mut rig) = rig(&a) else {
        return;
    };
    let b = sky("held_b.png", [40, 40, 230]);
    assert_eq!(rig.bakes(), 1);
    rig.scene.begin_sky_fade(&b, 1.0);
    assert_eq!(rig.bakes(), 0, "the old cube draws on");
    assert!(!rig.r.gpu_textures.contains_key(b.as_str()), "nor loaded");
    rig.scene.sky_loaded(true);
    assert_eq!(rig.bakes(), 1, "the new sky's");
    for _ in 0..3 {
        rig.scene.tick_sky_fade(0.25);
        assert_eq!(rig.bakes(), 0, "mixed, never baked again");
    }
    assert!(rig.r.gpu_textures.contains_key(a.as_str()));
    rig.scene.tick_sky_fade(0.25);
    assert_eq!(rig.bakes(), 0, "its cube is handed over");
    assert!(!rig.r.gpu_textures.contains_key(a.as_str()), "the old goes");
    assert!(rig.r.sky_fade.layers.is_empty() && rig.r.sky_fade.cube.is_none());
    assert_eq!(rig.bakes(), 0);
}

#[test]
fn gpu_a_fade_to_and_from_the_procedural_sky_keeps_its_tint() {
    let Some(mut rig) = rig("") else {
        return;
    };
    let b = sky("tint_b.png", [40, 40, 230]);
    rig.scene.ambient_color = Vec3::new(0.9, 0.2, 0.1);
    rig.scene.sky.cloud_coverage = 0.0;
    let own = rig.sky();
    rig.fade(&b);
    let start = rig.seen(0);
    assert!(near(start[0], own), "{start:?} {own:?}");
    assert!(start[1].x > 1.3 * start[1].z, "the tint is in: {start:?}");
    rig.scene.ambient_color = Vec3::ZERO;
    let kept = rig.seen(0);
    assert!(near(kept[0], start[0]) && near(kept[1], start[1]));
}
