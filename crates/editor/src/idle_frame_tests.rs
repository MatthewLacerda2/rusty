//! Drawing the editor is no edit: a frame that only shows leaves the unsaved mark
//! off, whatever the selected entity carries.

use super::EditorUi;
use rusty_edit::authoring::{add_component, create_entity, ComponentKind, Primitive};
use rusty_navigation::NavigationGraph;
use rusty_scene::Scene;
use rusty_script::scripting::ConsoleLogs;

/// One editor frame with no input, recorded as a full edit: whether an edit landed.
fn idle_frame(editor: &mut EditorUi, scene: &mut Scene) -> bool {
    let ctx = egui::Context::default();
    let mut nav = NavigationGraph::from_scene(scene);
    let (mut console, mut playing) = (ConsoleLogs::new(), false);
    scene.begin_edits();
    ctx.begin_pass(egui::RawInput::default());
    editor.draw(&ctx, scene, &mut console, &mut nav, &mut playing, None);
    ctx.end_pass().textures_delta.clear();
    scene.commit_edits()
}

#[test]
fn showing_a_fully_dressed_entity_is_no_edit() {
    let mut scene = Scene::new();
    let id = create_entity(&mut scene, "Everything", Some(Primitive::Box));
    let kinds = [
        ComponentKind::Light,
        ComponentKind::Collider,
        ComponentKind::RigidBody,
        ComponentKind::Texture,
        ComponentKind::NavMeshAgent,
        ComponentKind::Camera,
        ComponentKind::Particles,
        ComponentKind::PostProcessing,
        ComponentKind::Audio,
        ComponentKind::Animator,
        ComponentKind::Trail,
    ];
    for kind in kinds {
        add_component(&mut scene, id, kind);
    }
    let mut editor = EditorUi::new(Default::default());
    editor.selected_entity_id = Some(id);
    for frame in 0..3 {
        let edited = idle_frame(&mut editor, &mut scene);
        assert!(
            !edited,
            "frame {frame}: a frame that only shows edits nothing"
        );
    }
    // Nothing selected: the Inspector shows Scene Settings.
    editor.selected_entity_id = None;
    assert!(!idle_frame(&mut editor, &mut scene));
}
