//! Which focus holds the editor's edit window open: only a text field. The
//! viewport and a slider keep focus after their gesture, and the console after
//! Enter; neither may leave a window open. And Ctrl+Z takes nothing back.

use super::{repl_input_id, shortcuts, typing_holds_edits};
use crate::EditorUi;
use rusty_edit::authoring::create_entity;
use rusty_scene::Scene;

#[derive(Clone, Copy)]
enum Focus {
    Widget,
    /// A text field in the Inspector.
    TextField,
    /// The console's line, after Enter.
    Console,
}

/// One pass drawing a button and a text field (the console's id when `Focus::
/// Console`), focusing the one `focus` names.
fn pass(ctx: &egui::Context, focus: Focus, input: egui::RawInput, then: impl FnOnce()) {
    ctx.begin_pass(input);
    egui::Area::new(egui::Id::new("held_focus")).show(ctx, |ui| {
        let button = ui.button("slider");
        let mut text = String::new();
        let mut field = egui::TextEdit::singleline(&mut text);
        if let Focus::Console = focus {
            field = field.id(repl_input_id());
        }
        let field = ui.add(field);
        match focus {
            Focus::Widget => button.request_focus(),
            Focus::TextField | Focus::Console => field.request_focus(),
        }
    });
    then();
    ctx.end_pass().textures_delta.clear();
}

/// Press Ctrl+Z with `focus` held; whether the crate made before is still there,
/// and whether the focus would hold the editor's edit window open.
fn press_ctrl_z(focus: Focus) -> (bool, bool) {
    let mut scene = Scene::new();
    scene.begin_edits();
    let made = create_entity(&mut scene, "Crate", None);
    scene.commit_edits();
    let mut editor = EditorUi::new(Default::default());
    let ctx = egui::Context::default();
    pass(&ctx, focus, Default::default(), || {});
    let mut input = egui::RawInput::default();
    input.events.push(egui::Event::Key {
        key: egui::Key::Z,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::COMMAND,
    });
    let mut holds = false;
    pass(&ctx, focus, input, || {
        holds = typing_holds_edits(&ctx);
        shortcuts(&mut editor, &ctx, &mut scene);
    });
    (scene.world.contains(made), holds)
}

#[test]
fn a_widget_keeping_focus_after_its_gesture_holds_no_edit_open_and_ctrl_z_does_nothing() {
    assert_eq!(press_ctrl_z(Focus::Widget), (true, false));
}

#[test]
fn a_text_field_holds_the_edit_open_while_typed_into() {
    assert_eq!(press_ctrl_z(Focus::TextField), (true, true));
}

#[test]
fn the_console_edits_its_own_text_but_holds_no_edit_open() {
    assert_eq!(press_ctrl_z(Focus::Console), (true, false));
}
