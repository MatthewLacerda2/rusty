//! Play then Stop over two loaded scenes, then an unload: the unloaded scene's lightmap
//! pages leave the GPU, through the real restore (`edit::snapshot::SceneSnapshot`). Skips
//! with no adapter.

use glam::Vec3;

use rusty::edit::scenes::{load_additive, loaded_at, unload};
use rusty::edit::snapshot::SceneSnapshot;
use rusty::render::{RenderView, Renderer, OFFSCREEN_FORMAT};
use rusty::scene::create::{create_entity, create_live_light, Primitive};
use rusty::scene::lighting::lightmap_set::LightmapEntry;
use rusty::scene::{Camera, Scene};

const RES: u32 = 16;

fn lightmap_bytes(r: &mut Renderer, scene: &Scene) -> u64 {
    let mut view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, RES, RES);
    let out = view.color_target_view().unwrap();
    let eye = Camera::new(Vec3::new(0.0, 2.0, 3.0), -90.0, -30.0);
    r.render(&mut view, scene, &eye, &out, false);
    r.frame_counters.lightmap_bytes
}

/// Base `a` holds only a Mixed sun; `b` a floor on a page of its own.
fn files(dir: &std::path::Path) -> (String, String) {
    std::fs::create_dir_all(dir).unwrap();
    let file = |name: &str| rusty::core::paths::to_slash(&dir.join(name));
    let mut a = Scene::new();
    let sun = create_live_light(&mut a, "Sun", Primitive::DirectionalLight);
    a.lightmaps.channels.insert(sun, 0);
    a.lightmaps.lights.insert(sun);
    rusty::edit::save_to_file(&a, &file("a.scene")).unwrap();
    let page = file("b_page.png");
    image::RgbaImage::from_pixel(8, 8, image::Rgba([90, 90, 90, 255]))
        .save(&page)
        .unwrap();
    let mut b = Scene::new();
    let floor = create_entity(&mut b, "Floor", Some(Primitive::Plane));
    b.lightmaps.pages = vec![page];
    b.lightmaps.insert(LightmapEntry {
        entity: floor,
        page: 0,
        scale_offset: [1.0, 1.0, 0.0, 0.0],
    });
    rusty::edit::save_to_file(&b, &file("b.scene")).unwrap();
    (file("a.scene"), file("b.scene"))
}

#[test]
fn gpu_an_unload_after_stop_frees_the_scene_s_lightmap_pages() {
    let Some((mut r, _)) = rusty::render::test_gpu::headless_pair_or_skip(RES, RES) else {
        return;
    };
    let (a, b) = files(&crate::temp::dir().join("lightmap_play_unload"));
    let mut scene = Scene::new();
    rusty::edit::load_from_file(&mut scene, &a).unwrap();
    load_additive(&mut scene, Some(a.clone()), &b).unwrap();
    let snapshot = SceneSnapshot::capture(&scene);
    snapshot.restore(&mut scene);
    let held = lightmap_bytes(&mut r, &scene);
    assert!(held > 0, "b's page is bound");
    let handle = loaded_at(&scene, &b).unwrap().0;
    unload(&mut scene, handle).unwrap();
    let after = lightmap_bytes(&mut r, &scene);
    assert!(after < held, "b's page left the GPU: {after} vs {held}");
}
