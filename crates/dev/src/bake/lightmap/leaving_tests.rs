//! No bake's worker outlives what holds its job.

use std::time::{Duration, Instant};

use super::tests::{quick, scene, scene_path};
use super::*;
use rusty_lighting::lightmap::{Lightmap, Pass, PassSink};
use rusty_scene::lighting::settings::Lightmapper;

fn endless(name: &str) -> LightmapBakeJob {
    let heavy = BakeSettings {
        samples: 4096,
        ..quick()
    };
    let (mut scene, _, _) = scene();
    let path = scene_path(name);
    LightmapBakeJob::start(&mut scene, Some(&path), heavy, None, Default::default()).unwrap()
}

#[test]
fn dropping_a_running_bake_waits_for_its_worker() {
    let job = endless("leaving_drop");
    let worker = job.watch_worker();
    assert!(worker.upgrade().is_some(), "running");
    drop(job);
    assert!(worker.upgrade().is_none(), "the worker outlived its job");
}

#[test]
fn a_bake_left_behind_is_cancelled_and_waited_for_only_at_the_end() {
    let job = endless("leaving_end");
    let worker = job.watch_worker();
    let mut leaving = Leaving::default();
    leaving.add(job);
    assert!(!leaving.is_empty());
    drop(leaving);
    assert!(worker.upgrade().is_none(), "the worker outlived the editor");
}

#[test]
fn a_bake_left_behind_is_let_go_once_it_stopped() {
    let mut leaving = Leaving::default();
    leaving.add(endless("leaving_reap"));
    let deadline = Instant::now() + Duration::from_secs(60);
    while !leaving.is_empty() {
        assert!(Instant::now() < deadline, "never cancelled");
        std::thread::sleep(Duration::from_millis(5));
        leaving.reap();
    }
}

#[test]
fn a_cancelled_bake_starts_no_tracer() {
    let settings = BakeSettings {
        lightmapper: Lightmapper::Cpu,
        ..quick()
    };
    let input = gather_bake_input(&scene().0);
    let plan = Plan::of(&input, &settings, Default::default(), Held::Progressive).unwrap();
    let progress = BakeProgress::default();
    progress.cancel();
    let mut sink = |_: Pass, _: Vec<Lightmap>| {};
    let on = (None, &mut sink as &mut dyn PassSink);
    let cpu = |_: &mut dyn PassSink| panic!("it traced");
    let (maps, _) = plan.run((&input, &settings), &progress, on, cpu).unwrap();
    assert!(maps.is_none());
}
