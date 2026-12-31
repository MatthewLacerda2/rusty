//! The Material card's *Delete*: a click asks for a confirm listing the material's
//! users (Unity's lists none); confirming deletes it through the op
//! `Material.DeleteAsset` calls, forced, so each user falls back to its default material.
//! Listing users and deleting need the whole `Scene`, so the card only emits a
//! [`MaterialAction`], applied after the card pass.

use crate::EditorUi;
use rusty_edit::authoring::material as mat_ops;
use rusty_scene::{Scene, SceneId};

#[derive(Default)]
pub struct MaterialDelete {
    confirm: Option<Confirm>,
}

/// A delete waiting on its confirm.
struct Confirm {
    scene: SceneId,
    key: String,
    users: Vec<String>,
}

impl MaterialDelete {
    pub fn keep_scene(&mut self, scene: SceneId) {
        if self.confirm.as_ref().is_some_and(|c| c.scene != scene) {
            self.confirm = None;
        }
    }
}

/// What a click on the card asked for.
pub enum MaterialAction {
    Ask(String),
    Delete(String),
    Cancel,
}

pub(super) fn draw(
    ui: &mut egui::Ui,
    state: &MaterialDelete,
    key: &str,
    defined: bool,
    action: &mut Option<MaterialAction>,
) {
    if !defined {
        ui.label(format!("Asset: {key} (not defined: draws the default)"));
        return;
    }
    match &state.confirm {
        Some(c) if c.key == key => draw_confirm(ui, key, &c.users, action),
        _ => {
            ui.horizontal(|ui| {
                ui.label(format!("Asset: {key}"));
                if ui.button("Delete").clicked() {
                    *action = Some(MaterialAction::Ask(key.to_string()));
                }
            });
        }
    }
}

/// The confirm: the users the delete moves to their default material, and the two
/// answers.
fn draw_confirm(
    ui: &mut egui::Ui,
    key: &str,
    users: &[String],
    action: &mut Option<MaterialAction>,
) {
    ui.label(format!("Delete material {key}?"));
    if users.is_empty() {
        ui.label("Nothing uses it.");
    } else {
        ui.label("These move to their default material:");
        for user in users {
            ui.label(format!("• {user}"));
        }
    }
    ui.horizontal(|ui| {
        if ui.button("Delete").clicked() {
            *action = Some(MaterialAction::Delete(key.to_string()));
        }
        if ui.button("Cancel").clicked() {
            *action = Some(MaterialAction::Cancel);
        }
    });
}

/// Apply `action` to `scene`; `true` when the library changed.
pub(in crate::inspector) fn apply(
    editor: &mut EditorUi,
    scene: &mut Scene,
    action: MaterialAction,
) -> bool {
    let state = &mut editor.material_delete;
    match action {
        MaterialAction::Ask(key) => {
            let users = mat_ops::users(scene, &key);
            let users = users.iter().map(|u| mat_ops::describe(scene, u)).collect();
            let scene = scene.id();
            state.confirm = Some(Confirm { scene, key, users });
            false
        }
        MaterialAction::Cancel => {
            state.confirm = None;
            false
        }
        MaterialAction::Delete(key) => {
            state.confirm = None;
            let deleted = mat_ops::delete_asset(scene, &key, true);
            crate::report::failed("Delete material", deleted).is_some()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusty_components::MaterialComponent;

    #[test]
    fn ask_then_delete_takes_the_material_out_of_the_library() {
        let mut editor = EditorUi::new(Default::default());
        let mut scene = Scene::new();
        scene.materials.insert("tile".into(), Default::default());
        let id = scene.add_entity("Floor".into());
        let used = Some(MaterialComponent::new("tile"));
        scene.world.set_material(id, used);

        let ask = MaterialAction::Ask("tile".into());
        assert!(!apply(&mut editor, &mut scene, ask));
        let confirm = editor.material_delete.confirm.as_ref().unwrap();
        assert_eq!(confirm.users, [format!("entity {id} \"Floor\" slot 0")]);

        let delete = MaterialAction::Delete("tile".into());
        assert!(apply(&mut editor, &mut scene, delete));
        assert!(editor.material_delete.confirm.is_none());
        assert!(!scene.materials.contains_key("tile"));
    }

    #[test]
    fn a_scene_change_drops_the_confirm() {
        let mut editor = EditorUi::new(Default::default());
        let mut scene = Scene::new();
        scene.materials.insert("tile".into(), Default::default());
        let ask = MaterialAction::Ask("tile".into());
        apply(&mut editor, &mut scene, ask);

        let state = &mut editor.material_delete;
        state.keep_scene(scene.id());
        assert!(state.confirm.is_some(), "same scene");
        state.keep_scene(Scene::new().id());
        assert!(state.confirm.is_none());
    }
}
