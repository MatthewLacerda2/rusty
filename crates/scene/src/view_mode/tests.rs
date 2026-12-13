use super::{names, ViewMode, ViewModes, VIEW_MODES};

fn checkout_text(path: &str) -> String {
    let at = rusty_core::project::checkout().join(path);
    std::fs::read_to_string(&at).unwrap_or_else(|e| panic!("{}: {e}", at.display()))
}

/// `IndirectOnly` → `INDIRECT_ONLY`, the shader constant's spelling.
fn shouty(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_uppercase() && i > 0 {
            out.push('_');
        }
        out.push(c.to_ascii_uppercase());
    }
    out
}

#[test]
fn rows_are_sorted_by_name_with_unique_ids() {
    let sorted = names().windows(2).all(|w| w[0] < w[1]);
    assert!(sorted, "VIEW_MODES must stay sorted by name: {:?}", names());
    let mut ids: Vec<u32> = VIEW_MODES.iter().map(|r| r.id).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), VIEW_MODES.len(), "two rows share an id");
    assert_eq!(ViewMode::parse("Shaded"), Ok(ViewMode::SHADED));
}

#[test]
fn a_name_round_trips_and_an_unknown_one_lists_every_name() {
    for row in VIEW_MODES {
        let mode = ViewMode::parse(row.name).expect("a listed name parses");
        assert_eq!((mode.id(), mode.name()), (row.id, row.name));
    }
    let err = ViewMode::parse("albedo").expect_err("names are case-sensitive");
    assert!(err.contains("unknown view mode `albedo`"), "{err}");
    for name in names() {
        assert!(err.contains(name), "the error lists `{name}`: {err}");
    }
}

#[test]
fn shaded_unlists_a_camera_and_retain_keeps_the_free_view() {
    let albedo = ViewMode::parse("Albedo").expect("listed");
    let mut modes = ViewModes::default();
    modes.set(None, albedo);
    modes.set(Some(3), albedo);
    modes.set(Some(4), albedo);
    assert_eq!(modes.of(Some(3)), albedo);
    modes.set(Some(3), ViewMode::SHADED);
    assert_eq!(modes, {
        let mut m = ViewModes::default();
        m.set(None, albedo);
        m.set(Some(4), albedo);
        m
    });
    modes.retain(|id| id != 4);
    assert_eq!(
        (modes.of(None), modes.of(Some(4))),
        (albedo, ViewMode::SHADED)
    );
}

/// Each row but `"Shaded"` is a `const VIEW_<NAME>: u32 = <id>u;` the shader switches on, and
/// the shader declares no mode the table lacks.
#[test]
fn the_forward_shader_switches_on_every_row() {
    let wgsl = checkout_text("engine/shaders/forward/view_mode.wgsl");
    let declared = wgsl
        .lines()
        .filter(|l| l.starts_with("const VIEW_"))
        .count();
    for row in VIEW_MODES.iter().filter(|r| r.id != 0) {
        let line = format!("const VIEW_{}: u32 = {}u;", shouty(row.name), row.id);
        assert!(wgsl.contains(&line), "view_mode.wgsl lacks `{line}`");
    }
    assert_eq!(
        declared,
        VIEW_MODES.len() - 1,
        "a VIEW_ constant no row names"
    );
}

#[test]
fn the_camera_doc_names_every_mode() {
    let doc = checkout_text("docs/api/Camera.md");
    for name in names() {
        let row = format!("| `\"{name}\"` |");
        assert!(
            doc.contains(&row),
            "docs/api/Camera.md's view-mode table lacks `{row}`"
        );
    }
}

#[cfg(feature = "dev")]
#[test]
fn a_destroyed_camera_takes_its_mode_and_the_free_view_keeps_its() {
    let normals = ViewMode::parse("Normals").expect("listed");
    let mut scene = crate::Scene::new();
    let cam = scene.add_entity("Cam".into());
    scene.cameras.view_modes.set(Some(cam), normals);
    scene.cameras.view_modes.set(None, normals);
    scene.destroy_entity(cam);
    assert_eq!(scene.view_mode(Some(cam)), ViewMode::SHADED);
    assert_eq!(scene.view_mode(None), normals);
}
