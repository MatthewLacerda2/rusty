//! An export refuses a shipped scene whose lightmaps were never baked, naming it, unless told
//! to ship it anyway.

use super::{export_with, project};

#[test]
fn an_unbaked_scene_fails_the_export_unless_it_is_allowed() {
    let game = project(&[], "");
    let out = crate::temp::dir().join("out");
    let refused = export_with(&game, &out, &[]);
    let said = String::from_utf8_lossy(&refused.stderr);
    assert_eq!(refused.status.code(), Some(1), "{said}");
    assert!(
        said.contains("assets/scenes/default.scene: no recorded lightmap bake"),
        "{said}"
    );
    assert!(!out.join("project.rusty").exists(), "nothing ships");
    let allowed = export_with(&game, &out, &["--allow-stale-lighting"]);
    assert!(allowed.status.success(), "the override ships it");
}
