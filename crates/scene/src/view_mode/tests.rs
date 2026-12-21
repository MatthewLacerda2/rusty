use super::{names, ViewMode, ViewModes, VIEW_MODES};

fn checkout_text(path: &str) -> String {
    let at = rusty_core::project::checkout().join(path);
    std::fs::read_to_string(&at).unwrap_or_else(|e| panic!("{}: {e}", at.display()))
}

#[test]
fn rows_are_sorted_by_name_with_unique_ids() {
    let sorted = VIEW_MODES.windows(2).all(|w| w[0].name < w[1].name);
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

/// The doc's view-mode table is hand-written, row for row the table's, both ways.
#[test]
fn the_camera_doc_lists_exactly_the_modes() {
    let doc = checkout_text("docs/api/Camera.md");
    let documented: Vec<&str> = doc
        .lines()
        .filter_map(|line| line.strip_prefix("| `\""))
        .filter_map(|rest| rest.split_once("\"` |").map(|(name, _)| name))
        .collect();
    assert_eq!(
        documented,
        names(),
        "docs/api/Camera.md's view-mode table (`| `\"<Name>\"` | <what it shows> |`, sorted) \
         lists exactly VIEW_MODES' names"
    );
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
