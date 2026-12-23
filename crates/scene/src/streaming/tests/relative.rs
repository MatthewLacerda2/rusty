use super::*;

/// `Streaming.Open` hands the loader a relative project, where an absent file has no real
/// path to compare with the project's.
#[test]
fn a_missing_file_is_not_said_to_escape_a_relative_project() {
    let mut no_base = manifest(vec![]);
    no_base.base = "gone.scene".into();
    let no_piece = manifest(vec![piece("gone.scene", FLAT.0, FLAT.1)]);
    let mut no_stand_in = manifest(vec![piece("a.scene", FLAT.0, FLAT.1)]);
    no_stand_in.pieces[0].stand_in = Some("gone.hlod".into());
    let said = [no_base, no_piece, no_stand_in]
        .map(|m| refusal(&temp::relative(&project(&m, &["a.scene"]))));
    assert_eq!(
        said,
        [
            "world manifest: base scene is missing its file gone.scene",
            "world manifest: piece 0 (gone.scene) is missing its file gone.scene",
            "world manifest: piece 0 (a.scene)'s stand-in is missing its file gone.hlod",
        ]
    );
}
