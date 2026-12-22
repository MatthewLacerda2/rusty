//! A bake with nothing to trace, and one cancelled on the GPU.

use super::gpu_tests::{adapter, on};
use crate::bake::lightmap::tests::{scene, scene_path};
use crate::bake::lightmap::{bake_scene_lightmaps, BakeOutcome, LightmapBakeJob};
use rusty_scene::lighting::settings::{BakeSettings, Lightmapper};
use rusty_scene::Scene;

#[test]
fn gpu_an_empty_scene_bakes_nothing_and_a_cancel_on_the_gpu_ends_it() {
    if !adapter() {
        return;
    }
    let path = scene_path("backend_empty");
    let none = bake_scene_lightmaps(&mut Scene::new(), Some(&path), &on(Lightmapper::Gpu));
    assert_eq!(none, Ok(0));
    let endless = BakeSettings {
        samples: 4096,
        ..on(Lightmapper::Gpu)
    };
    let mut scene = scene().0;
    let start = LightmapBakeJob::start(&mut scene, Some(&path), endless, None, Default::default());
    let mut job = start.unwrap();
    job.cancel();
    while !job.is_finished() {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(job.poll(&mut scene), Some(BakeOutcome::Cancelled));
}
