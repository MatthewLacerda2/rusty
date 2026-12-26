//! The `Mesh` shape's target: this entity, or another with a mesh.

use super::{apply, Cx};
use rusty_components::EmitShape;
use rusty_edit::authoring::particles as particle_ops;

pub(super) fn draw_target(
    ui: &mut egui::Ui,
    cx: &mut Cx<'_>,
    target: Option<u32>,
    external: bool,
) -> bool {
    let label = |world: &rusty_ecs::World, id: u32| {
        let name = world.name(id).map_or(String::new(), |n| n.clone());
        format!("{name} (#{id})")
    };
    let mut picked = (target, external);
    let shown = match target {
        Some(id) => label(cx.0, id),
        None if external => "Missing".to_string(),
        None => "This entity".to_string(),
    };
    egui::ComboBox::from_label("Mesh of")
        .selected_text(shown)
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut picked, (None, false), "This entity");
            for id in cx.0.ids_with_mesh_where(|_| true) {
                ui.selectable_value(&mut picked, (Some(id), true), label(cx.0, id));
            }
        });
    let changed = picked != (target, external);
    if changed {
        let (target, external) = picked;
        apply(cx, |c| {
            particle_ops::set_shape(c, EmitShape::Mesh { target, external })
        });
    }
    changed
}
