//! A streamed piece's activation tick is a bench row, and a run that activates none has none.

use glam::Vec3;
use rusty_edit::split::split_scene;
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::streaming::Streaming;
use rusty_scene::Scene;

use super::{measure, Report};
use crate::harness::Harness;

fn row(report: &Report) -> Option<f64> {
    let found = report
        .metrics
        .iter()
        .find(|(m, _)| m == "stream_activation_max_ms");
    found.map(|(_, s)| s.avg)
}

#[test]
fn gpu_the_slowest_activation_tick_is_a_row_only_when_a_piece_activated() {
    let dir = rusty_test_support::temp::dir().join(format!("stream_row_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut scene = Scene::new();
    create_entity(&mut scene, "Walker", None);
    create_entity(&mut scene, "Box", Some(Primitive::Box));
    let path = dir.join("city.scene").to_string_lossy().into_owned();
    rusty_edit::save_to_file(&scene, &path).unwrap();
    split_scene(&path, Vec3::splat(10.0)).unwrap();

    let mut harness = Harness::new(dir.join("run"), "");
    harness.step(1);
    assert_eq!(row(&measure(&mut harness, 4)), None);
    let open = |harness: &Harness, run: &dyn Fn(&mut Scene)| {
        run(&mut harness.world.borrow().scene().borrow_mut());
    };
    open(&harness, &|s| {
        Streaming::open(s, &dir, "city.world.json").unwrap()
    });
    harness.step(1);
    open(&harness, &|s| {
        let walker = s.find_entity_by_name("Walker").unwrap();
        Streaming::set_source(s, walker).unwrap();
        Streaming::set_range(s, 6.0, 14.0).unwrap();
    });
    let ms = row(&measure(&mut harness, 8)).expect("the piece activated in the window");
    assert!(ms > 0.0, "{ms}");
    assert_eq!(row(&measure(&mut harness, 4)), None, "nothing new to load");
}
