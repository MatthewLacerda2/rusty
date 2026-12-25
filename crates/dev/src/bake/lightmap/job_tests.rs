use std::path::Path;
use std::time::Duration;

use super::tests::{quick, scene, scene_path};
use super::*;
use rusty_lighting::lightmap::BakeProgress;

fn finish(job: &mut LightmapBakeJob, scene: &mut Scene) -> BakeOutcome {
    let start = std::time::Instant::now();
    while start.elapsed() < std::time::Duration::from_secs(60) {
        if let Some(outcome) = job.poll(scene) {
            return outcome;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("the bake never finished");
}

#[test]
fn a_background_bake_applies_what_the_synchronous_one_does() {
    let (mut sync, floor, _) = scene();
    let path = scene_path("job_sync");
    bake_scene_lightmaps(&mut sync, Some(&path), &quick()).unwrap();
    let synchronous = std::fs::read(&sync.lightmaps.pages[0]).unwrap();

    let (mut scene, _, _) = scene();
    let path = scene_path("job_async");
    let mut job =
        LightmapBakeJob::start(&mut scene, Some(&path), quick(), None, Default::default()).unwrap();
    assert_eq!(job.scene_path(), path);
    assert_eq!(finish(&mut job, &mut scene), BakeOutcome::Baked(1));
    assert!(scene.lightmaps.get(floor).is_some());
    let background = std::fs::read(&scene.lightmaps.pages[0]).unwrap();
    assert_eq!(background, synchronous, "byte for byte");

    let (done, total) = job.progress();
    assert!(total > 0 && done == total);
    let (encoded, pages) = job.pages().expect("the encode ran");
    assert!(pages > 0 && encoded == pages, "every page encoded");
    assert_eq!(job.fraction(), 1.0);
    assert_eq!(job.poll(&mut scene), None, "a spent job reports once");
}

#[test]
fn a_cancelled_bake_keeps_the_previous_lightmaps() {
    let (mut scene, _, _) = scene();
    let path = scene_path("job_cancel");
    bake_scene_lightmaps(&mut scene, Some(&path), &quick()).unwrap();
    let before = scene.lightmaps.clone();

    let heavy = BakeSettings {
        samples: 4096,
        ..quick()
    };
    let mut job =
        LightmapBakeJob::start(&mut scene, Some(&path), heavy, None, Default::default()).unwrap();
    job.cancel();
    assert!(job.is_cancelled());
    assert_eq!(finish(&mut job, &mut scene), BakeOutcome::Cancelled);
    assert_eq!(scene.lightmaps, before);
    assert!(
        Path::new(&before.pages[0]).exists(),
        "its pages stay on disk"
    );
}

#[test]
fn a_cancel_during_the_encode_keeps_the_previous_lightmaps() {
    let input = gather_bake_input(&scene().0);
    let maps = rusty_lighting::lightmap::bake(&input, &quick());
    let cancelled = BakeProgress::default();
    cancelled.cancel();
    let path = scene_path("cancel_encode");
    assert_eq!(encode_pages(maps, 1024, &cancelled, &path), Ok(None));
    let (made, pages) = cancelled.pages().expect("it began");
    assert!(pages > 0 && made == 0, "and made no page");

    let (mut scene, _, _) = scene();
    let path = scene_path("job_cancel_encode");
    bake_scene_lightmaps(&mut scene, Some(&path), &quick()).unwrap();
    let before = scene.lightmaps.clone();
    let mut job =
        LightmapBakeJob::start(&mut scene, Some(&path), quick(), None, Default::default()).unwrap();
    while !job.is_finished() {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(
        job.pages().is_some_and(|(k, n)| k == n),
        "traced and encoded"
    );
    job.cancel();
    assert_eq!(finish(&mut job, &mut scene), BakeOutcome::Cancelled);
    assert_eq!(scene.lightmaps, before);
    assert!(
        Path::new(&before.pages[0]).exists(),
        "its pages stay on disk"
    );
}

#[test]
fn an_unsaved_scene_cannot_start_a_background_bake() {
    let (mut scene, _, _) = scene();
    let err = LightmapBakeJob::start(&mut scene, None, quick(), None, Default::default()).err();
    assert_eq!(err.as_deref(), Some(UNSAVED));
}
