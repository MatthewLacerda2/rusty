use glam::Vec3;
use std::path::Path;

use super::*;

#[test]
fn a_manifest_round_trips_through_its_file() {
    let m = manifest(vec![
        piece("a.scene", FLAT.0, FLAT.1),
        piece("b.scene", FLAT.1, Vec3::splat(20.0)),
    ]);
    let root = project(&m, &["a.scene", "b.scene"]);
    assert_eq!(WorldManifest::load(&root, "world/a.world.json"), Ok(m));
}

/// JSON cannot spell NaN, so a non-finite bound only arises in memory (a writer's bug).
#[test]
fn a_bound_that_is_not_finite_is_refused_naming_the_piece() {
    for bad in [f32::NAN, f32::INFINITY] {
        let m = manifest(vec![piece("a.scene", FLAT.0, Vec3::new(bad, 1.0, 1.0))]);
        let msg = m
            .check(&project(&m, &["a.scene"]), Path::new("world"))
            .expect_err("refused");
        assert!(
            msg.contains("piece 0 (a.scene)") && msg.contains("NaN or infinite"),
            "{msg}"
        );
    }
}

#[test]
fn min_above_max_on_any_axis_is_refused() {
    for axis in 0..3 {
        let mut max = FLAT.1;
        max[axis] = -1.0;
        let m = manifest(vec![piece("a.scene", FLAT.0, max)]);
        let msg = refusal(&project(&m, &["a.scene"]));
        assert!(
            msg.contains("piece 0 (a.scene)") && msg.contains("min above max"),
            "{msg}"
        );
    }
}

#[test]
fn a_duplicate_scene_is_refused_naming_the_second() {
    let two = vec![
        piece("a.scene", FLAT.0, FLAT.1),
        piece("./a.scene", FLAT.0, FLAT.1),
    ];
    let msg = refusal(&project(&manifest(two), &["a.scene"]));
    assert!(
        msg.contains("piece 1 (./a.scene)") && msg.contains("repeats"),
        "{msg}"
    );
}

#[test]
fn a_path_that_escapes_the_project_is_refused() {
    let m = manifest(vec![piece("../../outside.scene", FLAT.0, FLAT.1)]);
    let root = project(&m, &[]);
    std::fs::write(root.parent().expect("parent").join("outside.scene"), "{}").expect("outside");
    let msg = refusal(&root);
    assert!(
        msg.contains("piece 0") && msg.contains("escapes the project"),
        "{msg}"
    );
}

#[test]
fn a_missing_file_is_refused_naming_the_piece() {
    let m = manifest(vec![piece("gone.scene", FLAT.0, FLAT.1)]);
    let msg = refusal(&project(&m, &[]));
    assert!(
        msg.contains("piece 0 (gone.scene)") && msg.contains("missing its file"),
        "{msg}"
    );
}

#[test]
fn a_missing_base_is_refused() {
    let mut m = manifest(vec![]);
    m.base = String::new();
    assert!(refusal(&project(&m, &[])).contains("no base scene"));
    m.base = "nobase.scene".into();
    let msg = refusal(&project(&m, &[]));
    assert!(
        msg.contains("base scene") && msg.contains("missing its file"),
        "{msg}"
    );
}

#[test]
fn a_cell_that_is_not_positive_is_refused() {
    let mut m = manifest(vec![]);
    m.cell = Vec3::new(1.0, 0.0, 1.0);
    assert!(refusal(&project(&m, &[])).contains("cell"));
}

#[test]
fn a_listed_stand_in_round_trips_and_a_piece_without_one_writes_none() {
    let mut m = manifest(vec![
        piece("a.scene", FLAT.0, FLAT.1),
        piece("b.scene", FLAT.0, FLAT.1),
    ]);
    m.pieces[0].stand_in = Some("a.scene.hlod".into());
    let root = project(&m, &["a.scene", "a.scene.hlod", "b.scene"]);
    let text = std::fs::read_to_string(root.join("world/a.world.json")).expect("manifest");
    assert_eq!(text.matches("stand_in").count(), 1, "{text}");
    assert_eq!(WorldManifest::load(&root, "world/a.world.json"), Ok(m));
}

#[test]
fn a_stand_in_missing_shared_or_outside_the_project_is_refused_naming_the_piece() {
    let world = |stand_ins: [&str; 2]| {
        let mut m = manifest(vec![
            piece("a.scene", FLAT.0, FLAT.1),
            piece("b.scene", FLAT.0, FLAT.1),
        ]);
        for (piece, file) in m.pieces.iter_mut().zip(stand_ins) {
            piece.stand_in = Some(file.into());
        }
        let root = project(&m, &["a.scene", "a.scene.hlod", "b.scene"]);
        std::fs::write(root.parent().expect("parent").join("outside.hlod"), "").expect("outside");
        refusal(&root)
    };
    let missing = world(["a.scene.hlod", "b.scene.hlod"]);
    assert!(
        missing.contains("piece 1 (b.scene)'s stand-in is missing its file b.scene.hlod"),
        "{missing}"
    );
    let shared = world(["a.scene.hlod", "./a.scene.hlod"]);
    assert!(
        shared.contains("piece 1 (b.scene)") && shared.contains("already names"),
        "{shared}"
    );
    let outside = world(["../../outside.hlod", "b.scene.hlod"]);
    assert!(
        outside.contains("piece 0 (a.scene)'s stand-in escapes the project"),
        "{outside}"
    );
}
