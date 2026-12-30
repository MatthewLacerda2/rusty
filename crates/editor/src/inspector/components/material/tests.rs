use std::collections::BTreeMap;

use rusty_components::MaterialComponent;
use rusty_scene::{MaterialAsset, Scene};

use super::{define_if_edited, draw_material_card};
use crate::EditorUi;

/// One headless pass of the card over a slot holding `Wood`, on the preview tab or not.
fn show_wood(preview: bool) -> BTreeMap<String, MaterialAsset> {
    let mut editor = EditorUi::new(Default::default());
    editor.preview_tab_active = preview;
    let mut scene = Scene::new();
    let id = scene.add_entity("Part".into());
    let worn = Some(MaterialComponent::new("Wood"));
    scene.world.set_material(id, worn);
    let mut materials = BTreeMap::new();
    let mut action = None;
    let mut out = egui::Context::default().run_ui(Default::default(), |ui| {
        let world = &mut scene.world;
        draw_material_card(ui, &mut editor, world, id, &mut materials, &mut action);
    });
    out.textures_delta.clear();
    materials
}

#[test]
fn showing_the_card_of_an_undefined_name_defines_nothing() {
    for preview in [false, true] {
        assert!(show_wood(preview).is_empty(), "preview tab: {preview}");
    }
}

#[test]
fn an_edit_on_the_card_of_an_undefined_name_defines_it() {
    let mut materials = BTreeMap::new();
    define_if_edited(&mut materials, "Wood", |_| false);
    assert!(materials.is_empty());
    define_if_edited(&mut materials, "Wood", |shown| {
        shown.get_mut("Wood").unwrap().roughness = 0.2;
        false
    });
    assert_eq!(materials["Wood"].roughness, 0.2);
}
