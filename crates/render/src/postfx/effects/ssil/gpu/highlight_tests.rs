//! A lamp's highlight on a glossy floor is not passed on: it drew bright squares on what faces it.

use glam::Vec3;

use crate::test_gpu::headless_or_skip;
use crate::test_gpu::ssil::{block, eye, floor, on, point};
use crate::{readback, RenderView, Renderer, OFFSCREEN_FORMAT};
use rusty_components::LightMode;
use rusty_scene::Scene;

const SIZE: (u32, u32) = (640, 480);

fn rig(roughness: f32, bounces: u32) -> Scene {
    let mut scene = floor(rusty_components::Ssil {
        radius: 3.0,
        bounces,
        ..on(1.0)
    });
    for id in scene.world.ids_with_post_processing() {
        scene.world.post_processing_mut(id).unwrap().ssr.active = true;
    }
    scene.materials.get_mut("floor").unwrap().roughness = roughness;
    let white = [1.0, 1.0, 1.0];
    let back = (Vec3::new(0.0, 1.5, -6.0), Vec3::new(6.0, 3.0, 0.2));
    block(&mut scene, "back", back, white);
    for (name, x, color) in [
        ("left", -3.0, [1.0, 0.05, 0.05]),
        ("right", 3.0, [0.05, 1.0, 0.05]),
    ] {
        let side = (Vec3::new(x, 1.5, -4.5), Vec3::new(0.2, 3.0, 3.0));
        block(&mut scene, name, side, color);
    }
    let crate_at = (Vec3::new(0.7, 0.6, -5.0), Vec3::ONE);
    block(&mut scene, "box", crate_at, [0.5, 0.5, 0.5]);
    let lamp = scene.add_entity("Lamp".to_string());
    scene.world.transform_mut(lamp).unwrap().position = Vec3::new(-0.8, 1.9, -5.2);
    let mut light = point(14.0, LightMode::Realtime);
    light.range = 9.0;
    scene.world.set_light(lamp, Some(light));
    scene
}

fn settled(r: &mut Renderer, scene: &Scene) -> Vec<u8> {
    let mut view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, SIZE.0, SIZE.1);
    let out = view.color_target_view().unwrap();
    for _ in 0..12 {
        r.render(&mut view, scene, &eye(0.0), &out, false);
    }
    readback::read_texture_rgba8(
        &r.device,
        &r.queue,
        view.color_target().unwrap(),
        SIZE.0,
        SIZE.1,
    )
}

// Inside the box's near face, which looks down on the floor's highlight.
const FACE: (std::ops::Range<u32>, std::ops::Range<u32>) = (355..465, 184..284);

// The floor's diffuse light is the same at either roughness, so what the box takes from it is.
#[test]
fn gpu_a_highlight_on_a_glossy_floor_draws_no_bright_squares_on_what_faces_it() {
    let Some(mut r) = headless_or_skip(SIZE.0, SIZE.1) else {
        return;
    };
    for bounces in [1, 3] {
        let glossy = settled(&mut r, &rig(0.1, bounces));
        let rough = settled(&mut r, &rig(1.0, bounces));
        let over = FACE
            .1
            .flat_map(|y| FACE.0.map(move |x| ((y * SIZE.0 + x) * 4) as usize))
            .flat_map(|i| (i..i + 3).map(|c| i32::from(glossy[c]) - i32::from(rough[c])))
            .max()
            .unwrap();
        eprintln!("[ssil] glossy over rough on the box, {bounces} bounces: {over}");
        // Measured on lavapipe: 1, and 30 and 26 with the lobe passed on.
        assert!(over <= 6, "{over} levels at {bounces} bounces");
    }
}
