//! SSIL beside the cache: what each of them lights.

mod counted;
mod reach;
mod turn;

use super::corner::read;
use super::*;
use rusty_components::PostProcessingComponent;
use rusty_core::settings::quality::EffectQuality;

fn volume(scene: &mut Scene, set: impl Fn(&mut PostProcessingComponent)) {
    for id in scene.world.ids_with_post_processing() {
        set(&mut scene.world.post_processing_mut(id).unwrap());
    }
}

/// Each to the same 120 m.
fn patches_of(scene: &mut Scene, size: f32) {
    volume(scene, |v| {
        let cache = &mut v.surface_cache;
        (cache.active, cache.quality) = (true, EffectQuality::Custom);
        cache.patch_size = size;
        cache.rings = (4.0 / size).log2() as u32 + 1;
    });
}

fn ssil_on(scene: &mut Scene, on: bool) {
    volume(scene, |v| v.ssil.active = on);
}

/// By pixel: SSIL's light.
fn near(r: &Renderer, view: &RenderView) -> Vec<Vec3> {
    view.post_fx.ssil_result(&r.device, &r.queue)
}

fn at(light: &[Vec3], cam: &Camera, p: Vec3) -> Vec3 {
    let ndc = (cam.build_view_projection(ssil::W as f32 / ssil::H as f32)).project_point3(p);
    assert!(ndc.abs().max_element() < 1.0, "{p} is out of view: {ndc}");
    let x = ((ndc.x * 0.5 + 0.5) * ssil::W as f32) as usize;
    let y = ((0.5 - ndc.y * 0.5) * ssil::H as f32) as usize;
    light[y * ssil::W as usize + x]
}
