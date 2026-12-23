use super::*;

const SCENES: [&str; 2] = ["a.scene", "b.scene"];

/// Two pieces, each listing the stand-in given.
fn listing(stand_ins: [Option<&str>; 2]) -> WorldManifest {
    let pieces = SCENES.iter().zip(stand_ins).map(|(scene, stand_in)| Piece {
        stand_in: stand_in.map(str::to_string),
        ..piece(scene, FLAT.0, FLAT.1)
    });
    manifest(pieces.collect())
}

#[test]
fn a_piece_keeps_the_stand_in_it_lists_and_one_without_writes_no_line() {
    let m = listing([Some("a.scene.hlod"), None]);
    let json = m.to_json().expect("json");
    assert_eq!(json.matches("stand_in").count(), 1, "{json}");
    let root = project(&m, &["a.scene", "b.scene", "a.scene.hlod"]);
    assert_eq!(WorldManifest::load(&root, "world/a.world.json"), Ok(m));
}

#[test]
fn a_missing_stand_in_is_refused_naming_the_piece() {
    let said = refusal(&project(&listing([None, Some("gone.hlod")]), &SCENES));
    let why = "piece 1 (b.scene)'s stand-in is missing its file gone.hlod";
    assert!(said.contains(why), "{said}");
}

#[test]
fn a_stand_in_two_pieces_share_is_refused_however_it_is_spelled() {
    for again in ["a.hlod", "./a.hlod", "../world/a.hlod"] {
        let m = listing([Some("a.hlod"), Some(again)]);
        let said = refusal(&project(&m, &["a.scene", "b.scene", "a.hlod"]));
        let why = "piece 1 (b.scene)'s stand-in is an earlier piece's too";
        assert!(said.contains(why), "{said}");
    }
}

#[test]
fn a_stand_in_outside_the_project_is_refused() {
    let root = project(&listing([Some("../../out.hlod"), None]), &SCENES);
    std::fs::write(root.parent().expect("parent").join("out.hlod"), "").expect("outside");
    let said = refusal(&root);
    let why = "piece 0 (a.scene)'s stand-in escapes the project";
    assert!(said.contains(why), "{said}");
}
