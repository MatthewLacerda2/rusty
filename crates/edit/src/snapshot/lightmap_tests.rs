//! Play and Stop over several loaded scenes keep each scene's lightmap part: an unload after
//! Stop takes its pages out, a later load joins beside them.

use crate::scenes::{load_additive, save_all, unload};
use crate::snapshot::SceneSnapshot;
use crate::{load_from_file, save_to_file};
use rusty_scene::create::{create_entity, create_live_light, Primitive};
use rusty_scene::lighting::lightmap_set::LightmapEntry;
use rusty_scene::{read_scene_file, Scene};

/// `name`'s scene: a floor on a page of its own, `name.ktx2`.
fn lit(dir: &std::path::Path, name: &str) -> String {
    let mut scene = Scene::new();
    let floor = create_entity(&mut scene, &format!("{name}_floor"), Some(Primitive::Plane));
    scene.lightmaps.pages = vec![format!("{name}.ktx2")];
    scene.lightmaps.insert(LightmapEntry {
        entity: floor,
        page: 0,
        scale_offset: [1.0, 1.0, 0.0, 0.0],
    });
    let path = dir
        .join(format!("{name}.scene"))
        .to_string_lossy()
        .into_owned();
    save_to_file(&scene, &path).unwrap();
    path
}

/// Base `a` holds only a Mixed sun (a channel, no page); `b` joins it, then Play and Stop.
fn played() -> (Scene, String, String, std::path::PathBuf) {
    let dir = rusty_test_support::temp::dir();
    let mut a = Scene::new();
    let sun = create_live_light(&mut a, "Sun", Primitive::DirectionalLight);
    a.lightmaps.channels.insert(sun, 0);
    a.lightmaps.lights.insert(sun);
    let base = dir.join("a.scene").to_string_lossy().into_owned();
    save_to_file(&a, &base).unwrap();
    let b = lit(&dir, "b");
    let mut scene = Scene::new();
    load_from_file(&mut scene, &base).unwrap();
    load_additive(&mut scene, Some(base.clone()), &b).unwrap();
    let snapshot = SceneSnapshot::capture(&scene);
    snapshot.restore(&mut scene);
    (scene, base, b, dir)
}

fn handle(scene: &Scene, path: &str) -> u32 {
    crate::scenes::loaded_at(scene, path).unwrap().0
}

#[test]
fn an_unload_after_stop_takes_the_scene_s_pages_out_and_the_base_saves_none() {
    let (mut scene, base, b, _) = played();
    assert_eq!(scene.lightmaps.pages, ["b.ktx2"]);
    let hb = handle(&scene, &b);
    unload(&mut scene, hb).unwrap();
    assert!(scene.lightmaps.pages.is_empty(), "b's page left the set");
    assert!(scene.lightmaps.entries().next().is_none());
    save_all(&scene, Some(&base)).unwrap();
    let saved = read_scene_file(&base).unwrap().lightmaps;
    assert!(saved.pages.is_empty(), "a's file: {:?}", saved.pages);
    assert_eq!(saved.channels.len(), 1, "the sun keeps its channel");
}

#[test]
fn a_load_after_stop_joins_beside_b_s_part_and_b_outlives_the_base() {
    let (mut scene, base, b, dir) = played();
    let c = lit(&dir, "c");
    load_additive(&mut scene, Some(base.clone()), &c).unwrap();
    let hb = handle(&scene, &b);
    assert_eq!(scene.lightmaps.part_of_page(0), Some(hb), "b's page is b's");
    assert_eq!(scene.lightmaps.pages, ["b.ktx2", "c.ktx2"]);
    let ha = handle(&scene, &base);
    unload(&mut scene, ha).unwrap();
    let floor = scene.world.find_by_name("b_floor").unwrap();
    let entry = scene.lightmaps.get(floor).map(|e| e.page);
    let page = entry.and_then(|p| scene.lightmaps.pages.get(p as usize));
    assert_eq!(
        page.map(String::as_str),
        Some("b.ktx2"),
        "b draws its own page"
    );
    assert_eq!(scene.scene_lightmaps(Some(hb)).pages, ["b.ktx2"]);
}
