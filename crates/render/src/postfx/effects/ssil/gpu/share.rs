use std::collections::BTreeMap;

use glam::Vec3;

use crate::postfx::HDR_FORMAT;
use crate::test_gpu::ssil::{
    block, draw, eye, on, pixel_at, point, renderer, scene, set_bounces, view, LAMP,
};
use crate::test_gpu::ssil::{H, W};
use crate::{readback, RenderView, Renderer};
use rusty_components::{GrassRendererComponent, LightMode, RenderMode};
use rusty_scene::Scene;
use rusty_shadergen::recipe::{BlockSel, ParamValue, PassKind, ShaderRecipe};

/// Bakes a tint and points `r` at it.
fn tint(r: &mut Renderer) {
    let dir = rusty_test_support::temp::dir().join("ssil_share");
    std::fs::create_dir_all(&dir).unwrap();
    let dir = dir.to_str().unwrap().to_owned();
    let color = ParamValue::Vector(vec![0.2, 0.4, 1.0]);
    let block = BlockSel {
        id: "tint".into(),
        params: BTreeMap::from([("color".to_string(), color)]),
    };
    let recipe = ShaderRecipe {
        pass: PassKind::Surface,
        name: "share_tint".into(),
        blocks: vec![block],
    };
    rusty_shadergen::bake_recipe(&recipe, rusty_shadergen::engine_shader_dir(), &dir).unwrap();
    r.surface_shaders.set_dirs(vec![dir]);
}

/// The lit wall and floor, an authored box, an unlit one, a pane, and grass.
fn room([taa, ssr]: [bool; 2]) -> Scene {
    let (mut room, _) = scene(on(1.0), LAMP);
    let boxes = [("tinted", -1.6), ("bare", 1.6), ("pane", 0.4)];
    for (name, x) in boxes {
        let at = (Vec3::new(x, 0.6, -4.5), Vec3::splat(0.8));
        let id = block(&mut room, name, at, [0.7; 3]);
        if name == "bare" {
            // A mesh that is a light draws unlit.
            let glow = point(0.0, LightMode::Realtime);
            room.world.set_light(id, Some(glow));
        }
    }
    room.materials.get_mut("tinted").unwrap().shader = Some("share_tint".into());
    let pane = room.materials.get_mut("pane").unwrap();
    (pane.render_mode, pane.alpha) = (RenderMode::Transparent, 0.5);
    for id in room.world.ids_with_camera() {
        room.world.camera_mut(id).unwrap().taa_active = taa;
    }
    for id in room.world.ids_with_post_processing() {
        room.world.post_processing_mut(id).unwrap().ssr.active = ssr;
    }
    room.materials.get_mut("floor").unwrap().roughness = 0.2;
    let grass = GrassRendererComponent {
        mesh: Some("Box".into()),
        material: Some("wall".into()),
        density: 1.0,
        size: 0.2,
        ..Default::default()
    };
    let named = |id: &u32| room.world.name(*id).is_some_and(|n| *n == *"floor");
    let floor = room.world.ids_with_mesh().into_iter().find(named).unwrap();
    room.world.set_grass_renderer(floor, Some(grass));
    room
}

fn hdr(r: &Renderer, v: &RenderView) -> Vec<u8> {
    let texel = HDR_FORMAT.block_copy_size(None).unwrap();
    let target = &v.post_fx.scene_hdr.texture;
    readback::read_texture_bytes(&r.device, &r.queue, target, (W, H), texel)
}

/// The HDR alpha at `x` along the row of boxes.
fn alpha(r: &Renderer, v: &RenderView, at: Vec3) -> f32 {
    let (x, y) = pixel_at(at, 0.0);
    let from = ((y * W + x) * 8 + 6) as usize;
    let hdr = hdr(r, v);
    rusty_core::color::f16_to_f32(u16::from_le_bytes([hdr[from], hdr[from + 1]]))
}

const PATHS: [[bool; 2]; 3] = [[false, false], [true, false], [false, true]];

/// At one bounce the alpha is the share itself; a plain pipeline would leave the opacity, 1.
#[test]
fn gpu_every_surface_leaves_ssil_its_share_in_every_target_set() {
    let Some(mut r) = renderer() else { return };
    tint(&mut r);
    for (path, primed) in PATHS.into_iter().flat_map(|p| [(p, true), (p, false)]) {
        r.depth_priming = primed;
        let mut room = room(path);
        set_bounces(&mut room, 1);
        let mut v = view(&r);
        draw(&mut r, &mut v, &room, &eye(0.0));
        let [tinted, bare, wall] = [
            Vec3::new(-1.6, 0.7, -4.1),
            Vec3::new(1.6, 0.7, -4.1),
            Vec3::new(0.0, 2.0, -5.9),
        ]
        .map(|at| alpha(&r, &v, at));
        eprintln!("[ssil] {path:?} primed {primed}: {tinted}, {bare}, {wall}");
        assert!(tinted < 0.5, "authored: the lamp is behind it, {tinted}");
        assert_eq!(bare, 0.0, "unlit: it passes nothing on");
        assert!(wall > 0.5 && wall < 1.0, "the lamp's and the ambient's");
    }
}

#[test]
fn gpu_a_camera_draws_with_ssils_pipelines_only_while_it_runs_ssil() {
    let Some(mut r) = renderer() else { return };
    let built = |r: &Renderer| r.ssil_pipelines.lazies().filter(|p| p.is_built()).count();
    for path in PATHS {
        let mut room = room(path);
        let before = built(&r);
        for id in room.world.ids_with_post_processing() {
            room.world.post_processing_mut(id).unwrap().ssil.active = false;
        }
        let mut v = view(&r);
        draw(&mut r, &mut v, &room, &eye(0.0));
        assert_eq!(built(&r), before, "off, {path:?}");
        for id in room.world.ids_with_post_processing() {
            room.world.post_processing_mut(id).unwrap().ssil.active = true;
        }
        draw(&mut r, &mut v, &room, &eye(0.0));
        assert!(built(&r) > before, "on, {path:?}");
    }
}
