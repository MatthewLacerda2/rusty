//! The Collider card's Physics Material section. With an asset named, an edit writes
//! the asset, retuning every collider that uses it, as Unity's inspector edits a
//! `PhysicMaterial`; without one, it writes the collider's inline values.

use crate::widgets::DragRange;
use rusty_components::{ColliderComponent, CombineMode, PhysicsMaterial};
use rusty_ecs::World;
use rusty_edit::authoring::physics::collider as collider_ops;
use rusty_scene::physics_material;
use rusty_scene::Scene;

#[derive(Clone)]
struct Draft {
    entity: u32,
    text: String,
    pass: u64,
}

/// Asset values edited under a drag, written once it ends: a file write is an atomic
/// write, a write-log note and a cache generation bump, too much for every frame.
#[derive(Clone)]
struct Pending {
    asset: String,
    material: PhysicsMaterial,
}

fn draft_key() -> egui::Id {
    egui::Id::new("collider_material_asset_draft")
}

fn pending_key() -> egui::Id {
    egui::Id::new("collider_material_pending")
}

pub(super) fn draw(ui: &mut egui::Ui, world: &mut World, id: u32, collider: &ColliderComponent) {
    ui.separator();
    ui.label("Physics Material");
    if asset_field(ui, world, id, collider) {
        return;
    }
    let Some(asset) = &collider.material_asset else {
        if let Some(material) = draw_values(ui, collider.material) {
            if let Some(mut c) = world.collider_mut(id) {
                collider_ops::set_material(&mut c, material);
            }
        }
        return;
    };
    physics_material::poll();
    let pending = ui
        .data(|d| d.get_temp::<Pending>(pending_key()))
        .filter(|p| &p.asset == asset);
    let shown = match pending {
        Some(p) => p.material,
        None => match physics_material::lookup(asset) {
            Some(m) => m,
            None => {
                ui.label("Missing: the default material is used");
                return;
            }
        },
    };
    if let Some(material) = draw_values(ui, shown) {
        let pending = Pending {
            asset: asset.clone(),
            material,
        };
        ui.data_mut(|d| d.insert_temp(pending_key(), pending));
    }
    flush_pending(ui.ctx());
}

/// The Asset path field; true when it changed the collider's asset.
fn asset_field(ui: &mut egui::Ui, world: &mut World, id: u32, c: &ColliderComponent) -> bool {
    let saved = c.material_asset.clone().unwrap_or_default();
    let mut text = match ui.data(|d| d.get_temp::<Draft>(draft_key())) {
        Some(d) if d.entity == id => d.text,
        _ => saved.clone(),
    };
    let edit = ui
        .horizontal(|ui| {
            ui.label("Asset:");
            ui.text_edit_singleline(&mut text)
                .on_hover_text("A .physmat under assets/; empty for this collider's own values")
        })
        .inner;
    if edit.has_focus() {
        let pass = ui.ctx().cumulative_pass_nr();
        let draft = Draft {
            entity: id,
            text,
            pass,
        };
        ui.data_mut(|d| d.insert_temp(draft_key(), draft));
        return false;
    }
    if !edit.lost_focus() {
        return false;
    }
    ui.data_mut(|d| d.remove::<Draft>(draft_key()));
    let escaped = ui.input(|i| i.key_pressed(egui::Key::Escape));
    !escaped && text != saved && commit(world, id, text)
}

pub fn commit_abandoned(ctx: &egui::Context, scene: &mut Scene) -> bool {
    flush_pending(ctx);
    let Some(draft) = ctx.data(|d| d.get_temp::<Draft>(draft_key())) else {
        return false;
    };
    if draft.pass + 1 >= ctx.cumulative_pass_nr() {
        return false;
    }
    ctx.data_mut(|d| d.remove::<Draft>(draft_key()));
    let saved = scene
        .world
        .collider(draft.entity)
        .and_then(|c| c.material_asset.clone());
    saved.unwrap_or_default() != draft.text && commit(&mut scene.world, draft.entity, draft.text)
}

fn commit(world: &mut World, id: u32, text: String) -> bool {
    let Some(mut c) = world.collider_mut(id) else {
        return false;
    };
    match collider_ops::set_material_asset(&mut c, Some(text)) {
        Ok(()) => true,
        Err(e) => {
            log::warn!("[Physics] Collider asset: {e}");
            false
        }
    }
}

/// Write the pending asset edit once nothing is being dragged.
fn flush_pending(ctx: &egui::Context) {
    if ctx.dragged_id().is_some() {
        return;
    }
    let Some(p) = ctx.data(|d| d.get_temp::<Pending>(pending_key())) else {
        return;
    };
    ctx.data_mut(|d| d.remove::<Pending>(pending_key()));
    if physics_material::lookup(&p.asset) == Some(p.material) {
        return;
    }
    if let Err(e) = physics_material::write(&p.asset, p.material) {
        log::warn!("[Physics] {e}");
    }
}

/// Friction, bounciness and a combine mode for each (Unity's `PhysicMaterial`).
fn draw_values(ui: &mut egui::Ui, mut m: PhysicsMaterial) -> Option<PhysicsMaterial> {
    let mut changed = ui
        .horizontal(|ui| {
            ui.label("Friction:");
            let mut c = ui
                .add(
                    egui::DragValue::new(&mut m.friction)
                        .speed(0.01)
                        .ranged(0.0..=10.0),
                )
                .changed();
            ui.label("Bounciness:");
            c |= ui
                .add(
                    egui::DragValue::new(&mut m.bounciness)
                        .speed(0.01)
                        .ranged(0.0..=1.0),
                )
                .changed();
            c
        })
        .inner;
    changed |= ui
        .horizontal(|ui| {
            ui.label("Sound Absorption:")
                .on_hover_text("Of the sound that meets it: concrete 0.05, a curtain 0.6");
            let value = egui::DragValue::new(&mut m.sound_absorption);
            ui.add(value.speed(0.01).ranged(0.0..=1.0)).changed()
        })
        .inner;
    changed |= ui
        .horizontal(|ui| {
            ui.label("Sound Blocking:").on_hover_text(
                "Of a sound behind it that it holds back: concrete 1, wood 0.5, glass 0.25",
            );
            let value = egui::DragValue::new(&mut m.sound_blocking);
            ui.add(value.speed(0.01).ranged(0.0..=1.0)).changed()
        })
        .inner;
    changed |= combine_combo(ui, "Friction Combine", &mut m.friction_combine);
    changed |= combine_combo(ui, "Bounce Combine", &mut m.bounce_combine);
    changed.then_some(m)
}

fn combine_combo(ui: &mut egui::Ui, label: &str, mode: &mut CombineMode) -> bool {
    let before = *mode;
    egui::ComboBox::from_label(label)
        .selected_text(mode.name())
        .show_ui(ui, |ui| {
            for m in CombineMode::ALL {
                ui.selectable_value(mode, m, m.name());
            }
        });
    *mode != before
}
