//! A loaded set with one scene left in it bakes as one scene; several loaded refuse every
//! verb that writes beside the active scene but the lightmap bake (`lightmap::scenes`).

use crate::session::Session;

/// A session open on `base.scene`, `level.scene` loaded beside it.
fn two_loaded(tag: &str) -> (Session, String, String) {
    two_loaded_with(tag, |_| {})
}

/// `base` as `with` leaves it.
fn two_loaded_with(tag: &str, with: impl Fn(&mut rusty_scene::Scene)) -> (Session, String, String) {
    let dir = rusty_test_support::temp::dir().join(tag);
    std::fs::create_dir_all(&dir).unwrap();
    let path = |name: &str| rusty_core::paths::to_slash(&dir.join(name));
    let (base, level) = (path("base.scene"), path("level.scene"));
    for (file, name) in [(&base, "Player"), (&level, "Door")] {
        let mut scene = rusty_scene::Scene::new();
        scene.add_entity(name.into());
        if file == &base {
            with(&mut scene);
        }
        rusty_edit::save_to_file(&scene, file).unwrap();
    }
    let s = Session::new(&base).unwrap();
    s.eval(&format!("Scene.Load('{level}', 'Additive')"))
        .unwrap();
    (s, base, level)
}

#[test]
fn every_verb_writing_beside_the_active_scene_is_refused_with_several_loaded() {
    let (s, base, _) = two_loaded("one_left_refused");
    let before = std::fs::read_to_string(&base).unwrap();
    for verb in [
        "Lighting.Generate()",
        "Lighting.Bake()",
        "Lighting.BakeOcclusion()",
        "Reflection.Bake()",
        "Navigation.Bake()",
    ] {
        let err = s.eval(verb).unwrap_err();
        assert!(err.contains("several scenes loaded"), "{verb}: {err}");
    }
    assert_eq!(std::fs::read_to_string(&base).unwrap(), before);
}

#[test]
fn after_an_unload_the_scene_left_generates_lighting() {
    let (s, _, level) = two_loaded("one_left_generate");
    s.eval(&format!("Scene.Unload('{level}')")).unwrap();
    s.eval("Lighting.Generate()").unwrap();
    s.eval("Lighting.BakeOcclusion()").unwrap();
}

#[test]
fn the_scene_left_after_an_unload_of_the_first_refuses_with_a_remedy() {
    let (s, base, level) = two_loaded("one_left_joined");
    s.eval(&format!("Scene.Unload('{base}')")).unwrap();
    let err = s.eval("Lighting.Generate()").unwrap_err();
    assert!(
        err.contains("loaded additively") && err.contains(&level),
        "{err}"
    );
}

/// Renders: the queue bakes the base's probes. Alone, in the scenes' folder: the queue keeps
/// its record under the working directory.
#[test]
fn gpu_the_queue_reopens_the_scene_left_so_a_save_keeps_its_bake() {
    rusty_test_support::alone!(the_queue_reopens_the_scene_left);
}

fn the_queue_reopens_the_scene_left() {
    let probes = |scene: &mut rusty_scene::Scene| {
        let to = glam::Vec3::new(1.0, 0.0, 0.0);
        scene.probes.fill_grid(glam::Vec3::ZERO, to, 1.0);
    };
    let (s, base, level) = two_loaded_with("one_left_queue", probes);
    let dir = std::path::Path::new(&base).parent().unwrap();
    // lint: allow(statement-opt-out) the working-directory move, not a clock read
    #[expect(
        clippy::disallowed_methods,
        reason = "a process of its own (`alone!`), so no other test sees the move"
    )]
    std::env::set_current_dir(dir).unwrap();
    s.eval(&format!("Scene.Unload('{level}')")).unwrap();
    let before = std::fs::read_to_string(&base).unwrap();
    s.eval(&format!("Lighting.GenerateScenes({{ '{base}' }})"))
        .unwrap();
    let baked = std::fs::read_to_string(&base).unwrap();
    assert_ne!(baked, before, "the bake wrote the file");
    {
        let scene = s.world().scene().borrow();
        assert!(!rusty_edit::has_unsaved_edits(&scene, &base), "read again");
        assert!(scene.loaded.handles().is_empty(), "one scene, opened alone");
    }
    s.eval("Scene.Save()").unwrap();
    assert_eq!(
        std::fs::read_to_string(&base).unwrap(),
        baked,
        "the bake kept"
    );
}
