//! SSIL beside the cache: what each of them lights.

mod counted;
mod guess;
mod reach;
mod seam;
mod turn;

use super::corner::read;
use super::*;
use crate::postfx::effects::ssil::result_texels;
use rusty_components::PostProcessingComponent;
use rusty_core::settings::quality::EffectQuality;
use rusty_scene::lighting::lightmap_set::LightmapEntry;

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
    result_texels(&view.post_fx, &r.device, &r.queue)
}

/// By pixel: what the opaque pass left.
fn drawn(r: &Renderer, view: &RenderView) -> Vec<Vec3> {
    let hdr = &view.post_fx.scene_hdr.texture;
    let size = (ssil::W, ssil::H);
    let bytes = crate::readback::read_texture_bytes(&r.device, &r.queue, hdr, size, 8);
    let half = |b: &[u8]| crate::motion::gpu_fixture::f16_to_f32(u16::from_le_bytes([b[0], b[1]]));
    let texel = |t: &[u8]| Vec3::new(half(&t[..2]), half(&t[2..4]), half(&t[4..6]));
    bytes.chunks(8).map(texel).collect()
}

/// Gives each a dim grey lightmap of its own.
fn page(scene: &mut Scene, names: &[&str]) {
    let file = format!("pairing_page_{}.png", std::process::id());
    let page = rusty_test_support::temp::dir().join(file);
    let grey = image::RgbaImage::from_pixel(8, 8, image::Rgba([40, 40, 40, 255]));
    grey.save(&page).unwrap();
    scene.lightmaps.pages = vec![page.to_string_lossy().into_owned()];
    for name in names {
        let entity = scene.find_entity_by_name(name).unwrap();
        scene.lightmaps.insert(LightmapEntry {
            entity,
            page: 0,
            scale_offset: [1.0, 1.0, 0.0, 0.0],
        });
    }
}

fn at(light: &[Vec3], cam: &Camera, p: Vec3) -> Vec3 {
    let ndc = (cam.build_view_projection(ssil::W as f32 / ssil::H as f32)).project_point3(p);
    assert!(ndc.abs().max_element() < 1.0, "{p} is out of view: {ndc}");
    let x = ((ndc.x * 0.5 + 0.5) * ssil::W as f32) as usize;
    let y = ((0.5 - ndc.y * 0.5) * ssil::H as f32) as usize;
    light[y * ssil::W as usize + x]
}
