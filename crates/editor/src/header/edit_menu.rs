use egui::{Key, KeyboardShortcut, Modifiers};
use egui_phosphor::regular as icon;

use crate::{hierarchy, EditorUi};
use rusty_scene::Scene;

const DELETE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::Delete);

/// The REPL line's widget id: each line is an edit window of its own.
pub(crate) fn repl_input_id() -> egui::Id {
    egui::Id::new("rusty.repl_input")
}

/// Any focused text field but the console holds the edit window open.
pub fn typing_holds_edits(ctx: &egui::Context) -> bool {
    ctx.text_edit_focused() && ctx.memory(|m| m.focused()) != Some(repl_input_id())
}

pub(super) fn shortcuts(editor: &mut EditorUi, ctx: &egui::Context, scene: &mut Scene) {
    if scene.is_playing() || ctx.text_edit_focused() {
        return;
    }
    let Some(selected) = editor.selected_entity_id else {
        return;
    };
    if ctx.input_mut(|i| i.consume_shortcut(&DELETE)) {
        hierarchy::delete(editor, scene, selected);
    }
}

/// The Edit menu: Delete for the selection, greyed out in Play and when
/// nothing is selected; it holds nothing else, as an edit is taken back by editing it back.
pub(super) fn edit_menu(editor: &mut EditorUi, ui: &mut egui::Ui, scene: &mut Scene) {
    let playing = scene.is_playing();
    ui.menu_button("Edit", |ui| {
        let selected = editor.selected_entity_id;
        let delete = selected.map(|_| "Delete".to_owned());
        if item(ui, icon::TRASH, delete, "Delete", &DELETE, playing) {
            if let Some(id) = selected {
                hierarchy::delete(editor, scene, id);
            }
            ui.close();
        }
    });
}

/// One menu entry: `label` when there is something to act on, `fallback` greyed out when not.
fn item(
    ui: &mut egui::Ui,
    glyph: &str,
    label: Option<String>,
    fallback: &str,
    shortcut: &KeyboardShortcut,
    playing: bool,
) -> bool {
    let enabled = label.is_some() && !playing;
    let text = format!("{glyph}  {}", label.as_deref().unwrap_or(fallback));
    let button = egui::Button::new(text).shortcut_text(ui.ctx().format_shortcut(shortcut));
    ui.add_enabled(enabled, button).clicked()
}

#[cfg(test)]
#[path = "edit_menu_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "delete_tests.rs"]
mod delete_tests;
