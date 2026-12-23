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

/// `Streaming.Open` hands the loader a relative project, where an absent file has no real
/// path to compare with the project's.
#[test]
fn a_missing_file_is_not_said_to_escape_a_relative_project() {
    let mut no_base = manifest(vec![]);
    no_base.base = "gone.scene".into();
    let no_piece = manifest(vec![piece("gone.scene", FLAT.0, FLAT.1)]);
    let mut no_stand_in = manifest(vec![piece("a.scene", FLAT.0, FLAT.1)]);
    no_stand_in.pieces[0].stand_in = Some("gone.hlod".into());
    for (m, why) in [
        (no_base, "base scene is missing its file gone.scene"),
        (
            no_piece,
            "piece 0 (gone.scene) is missing its file gone.scene",
        ),
        (
            no_stand_in,
            "piece 0 (a.scene)'s stand-in is missing its file gone.hlod",
        ),
    ] {
        let said = refusal(&temp::relative(&project(&m, &["a.scene"])));
        assert!(said.contains(why), "{said}");
    }
}
