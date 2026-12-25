//! A walk's rows: what is resident over it, and the pieces that joined and left.

use glam::Vec3;
use rusty_edit::split::split_scene;
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::streaming::Streaming;
use rusty_scene::Scene;

use super::{bench, walk, Held, Residency, WALK_SCRIPT};
use crate::bench::scenes::{Extra, Options};
use crate::bench::Samples;
use crate::harness::Harness;

#[test]
fn gpu_a_walk_counts_the_pieces_that_joined_and_left_and_the_entities_resident() {
    let dir = rusty_test_support::temp::dir().join(format!("walk_rows_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut scene = Scene::new();
    create_entity(&mut scene, "Walker", None);
    create_entity(&mut scene, "Box", Some(Primitive::Box));
    let path = dir.join("city.scene").to_string_lossy().into_owned();
    rusty_edit::save_to_file(&scene, &path).unwrap();
    split_scene(&path, Vec3::splat(10.0)).unwrap();

    let mut harness = Harness::new(dir.join("run"), "");
    harness.step(1);
    let edit = |harness: &Harness, run: &dyn Fn(&mut Scene)| {
        run(&mut harness.world.borrow().scene().borrow_mut());
    };
    edit(&harness, &|s| {
        Streaming::open(s, &dir, "city.world.json").unwrap()
    });
    harness.step(1);
    edit(&harness, &|s| {
        let walker = s.find_entity_by_name("Walker").unwrap();
        Streaming::set_source(s, walker).unwrap();
        Streaming::set_range(s, 6.0, 14.0).unwrap();
    });
    let near = walk(&mut harness, 8);
    let value = |report: &super::SceneReport, row: &str| report.row(row).map(|r| r.avg);
    assert_eq!(value(&near, "stream_joined"), Some(1.0));
    assert_eq!(value(&near, "stream_left"), Some(0.0));
    let most = value(&near, "entities_resident_max").unwrap();
    assert_eq!(most, 2.0, "the walker and the box");
    assert!(value(&near, "entities_resident").unwrap() <= most);
    assert!(value(&near, "wall_max_ticks_after_change").is_none_or(|ticks| ticks < 8.0));
    let split =
        |row: &&crate::bench::scenes::report::Row| row.metric.starts_with("wall_max.render.");
    assert!(near.rows.iter().any(|r| split(&r)));
    assert!(value(&near, "stream_change_max_ms").unwrap() <= value(&near, "wall_ms_max").unwrap());

    edit(&harness, &|s| {
        let walker = s.find_entity_by_name("Walker").unwrap();
        s.world
            .set_world_position(walker, Vec3::new(500.0, 0.0, 0.0));
    });
    let gone = walk(&mut harness, 8);
    assert_eq!(value(&gone, "stream_joined"), Some(0.0));
    assert_eq!(value(&gone, "stream_left"), Some(1.0));
    assert_eq!(value(&gone, "entities_resident_max"), Some(2.0 - 1.0));
}

fn seen(frames: &[(f64, bool)]) -> Residency {
    let mut seen = Residency::default();
    for &(wall, changed) in frames {
        seen.time(Some(wall), changed, &vec![("cpu.a".into(), wall)]);
        seen.ticks += 1;
    }
    seen
}

#[test]
fn the_change_row_covers_the_frame_after_a_change_too() {
    let seen = seen(&[(500.0, false), (10.0, true), (80.0, false), (300.0, false)]);
    assert_eq!(seen.change.ms, Some(80.0));
    assert_eq!(seen.change.split, [("cpu.a".to_string(), 80.0)]);
}

#[test]
fn the_longest_frame_says_its_split_and_the_ticks_since_a_change() {
    let late = seen(&[
        (9.0, true),
        (5.0, true),
        (6.0, false),
        (70.0, false),
        (8.0, true),
    ]);
    assert_eq!(late.longest.ms, Some(70.0));
    assert_eq!(late.longest.split, [("cpu.a".to_string(), 70.0)]);
    assert_eq!((late.longest_tick, late.longest_since), (3, Some(2)));
    assert_eq!(seen(&[(50.0, false), (5.0, true)]).longest_since, None);
}

#[test]
fn gpu_a_walk_says_its_overrides_and_compares_with_the_walk_in_the_baseline() {
    let dir = rusty_test_support::temp::dir().join(format!("walk_against_{}", std::process::id()));
    let scenes = dir.join("project/assets/scenes");
    std::fs::create_dir_all(&scenes).unwrap();
    std::fs::create_dir_all(dir.join("project/assets/scripts")).unwrap();
    std::fs::write(dir.join("project").join(WALK_SCRIPT), "return {}").unwrap();
    let mut scene = Scene::new();
    create_entity(&mut scene, "Box", Some(Primitive::Box));
    let path = scenes.join("city.scene").to_string_lossy().into_owned();
    rusty_edit::save_to_file(&scene, &path).unwrap();
    let run = |out: &str, extra: &Extra| {
        let opts = Options {
            size: (64, 36),
            warm: false,
            frames: 4,
            ..Options::default()
        };
        let (root, out) = (dir.join("project"), dir.join(out));
        bench(&root, "city", Default::default(), &out, opts, extra).unwrap()
    };

    run("kept", &Extra::default());
    let extra = Extra {
        baseline: Some(dir.join("kept")),
        set: vec!["render.shadows=false".into()],
        ..Extra::default()
    };
    let report = run("now", &extra);
    assert_eq!(report.set, extra.set);
    let kept = dir.join("kept").display().to_string();
    assert_eq!(report.baseline, Some(kept));
    let warnings = report.warnings.join("\n");
    assert!(
        warnings.contains("other --set overrides (none -> render.shadows=false)"),
        "{warnings}"
    );
}

#[test]
fn a_frame_is_split_into_its_own_rows_alone() {
    let mut held = Held::default();
    let mut samples = Samples::default();
    samples.push("cpu_clock_pct", 100.0);
    samples.push("cpu.rebake_nav", 3.0);
    samples.push("renderer_clock_pct", 100.0);
    samples.push("render.late", 9.0);
    held.split_of(&samples);
    samples.push("cpu_clock_pct", 50.0);
    samples.push("cpu.rebake_nav", 300.0);
    samples.push("renderer_clock_pct", 25.0);
    samples.push("render.scene", 2.0);
    samples.push("cpu.animate", 0.01);
    samples.push("gpu_ms", 1.0);
    samples.push("gpu_raw_ms", 2.0);
    samples.push("draw_outside_ms", 7.0);
    let split = held.split_of(&samples);
    let want = [
        ("cpu.rebake_nav", 600.0), // on the wall, at half the reference clock
        ("render.scene", 8.0),     // by the draw's own, a quarter
        ("gpu_raw_ms", 2.0),
        ("draw_outside_ms", 7.0),
    ];
    assert_eq!(split, want.map(|(row, ms)| (row.to_string(), ms)));
}
