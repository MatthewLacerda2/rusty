use super::super::preview_tests::run;
use super::super::tests::quick;
use super::super::{BakeOutcome, LightmapBakeJob};
use super::tests::two_scenes;

#[test]
fn the_editor_s_bake_writes_each_loaded_scene_s_pages_beside_its_own_file() {
    let (mut scene, floor, b) = two_scenes("job", true);
    let a = scene.loaded.path_of(0).unwrap().to_string();
    let b_path = scene.loaded.path_of(b).unwrap().to_string();
    let mut job =
        LightmapBakeJob::start(&mut scene, Some(&a), quick(), None, Default::default()).unwrap();
    assert_eq!(run(&mut job, &mut scene).0, BakeOutcome::Baked(2));
    let own = scene.scene_lightmaps(Some(b));
    let beside = |pages: &[String], path: &str| {
        !pages.is_empty()
            && pages
                .iter()
                .all(|p| p.starts_with(&format!("{path}.lightmaps")))
    };
    assert!(beside(&own.pages, &b_path), "{own:?}");
    assert_eq!(
        own.get(floor).map(|e| e.page),
        Some(0),
        "b's file counts from 0"
    );
    assert!(beside(&scene.scene_lightmaps(Some(0)).pages, &a));
    let page = scene.lightmaps.get(floor).unwrap().page;
    assert_eq!(
        scene.lightmaps.part_of_page(page),
        Some(b),
        "the World's set keeps its parts, so an unload frees b's pages"
    );
    scene.unload_scene(b).unwrap();
    assert!(beside(&scene.lightmaps.pages, &a), "only a's pages left");
}
