use crate::widgets::DragRange;
use crate::EditorUi;
use egui_phosphor::regular as icon;
use rusty_asset::{MeshColliderKind, SubObjectCollider};
use rusty_scene::Scene;
use std::path::Path;

pub fn draw(ui: &mut egui::Ui, editor: &mut EditorUi, scene: &mut Scene, path: &str) {
    let filename = Path::new(path)
        .file_name()
        .and_then(|f| f.to_str())
        .unwrap_or(path);

    ui.heading(format!("{}  Model: {}", icon::CUBE, filename));
    ui.add_space(5.0);

    draw_metadata(ui, path);
    ui.add_space(10.0);
    ui.separator();
    ui.add_space(5.0);

    draw_sub_objects(ui, path);

    ui.heading("Model Import Settings");
    ui.add_space(5.0);
    draw_scale_factor(ui, scene, path);
    draw_lightmap_uvs(ui, scene, path);
    draw_mesh_lods(ui, scene, path);

    ui.add_space(15.0);
    ui.separator();
    ui.add_space(5.0);

    ui.heading("Instantiation");
    ui.add_space(5.0);

    if ui
        .add(
            egui::Button::new(format!("{}  Instantiate into Scene", icon::PLUS))
                .min_size(egui::Vec2::new(140.0, 24.0)),
        )
        .clicked()
    {
        instantiate(editor, scene, path);
    }
}

fn draw_metadata(ui: &mut egui::Ui, path: &str) {
    let ext = Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_uppercase();
    super::metadata::draw_metadata_card(ui, path, |ui| {
        ui.label(format!("Type: {} Model Asset", ext));
    });
}

/// Scale Factor: Unity's model-import drag, kept in the `.meta` sidecar. Mid-drag the
/// value waits in egui's memory: the verb skips a factor the sidecar already holds, so
/// the sidecar keeps the old one until release.
fn draw_scale_factor(ui: &mut egui::Ui, scene: &mut Scene, path: &str) {
    let held = egui::Id::new(("model_scale_factor", path));
    let stored = rusty_asset::sidecar::load(Path::new(path))
        .unwrap_or_default()
        .scale;
    let mut scale = ui.data(|d| d.get_temp::<f32>(held)).unwrap_or(stored);
    let r = ui
        .horizontal(|ui| {
            ui.label("Scale Factor:");
            ui.add(
                egui::DragValue::new(&mut scale)
                    .speed(0.01)
                    .ranged(rusty_asset::scale_factor::MIN_SCALE..=f32::MAX),
            )
        })
        .inner;
    if r.drag_stopped() || (r.changed() && !r.dragged()) {
        ui.data_mut(|d| d.remove::<f32>(held));
        let set = rusty_edit::asset_instance::set_model_scale_factor(scene, path, scale);
        // The instances rebuild outside the edit window, so they mark the scene here.
        if set.is_ok_and(|n| n > 0) {
            scene.mark_unsaved();
        }
    } else if r.dragged() {
        ui.data_mut(|d| d.insert_temp(held, scale));
    } else {
        ui.data_mut(|d| d.remove::<f32>(held));
    }
}

/// Mid-drag only the sidecar is written, so a knob dragged over a big level re-imports
/// once, at release.
fn draw_lightmap_uvs(ui: &mut egui::Ui, scene: &mut Scene, path: &str) {
    let source = Path::new(path);
    let stored = rusty_asset::sidecar::load(source)
        .unwrap_or_default()
        .lightmap_uvs;
    let mut s = stored;
    let mut commit = ui
        .checkbox(&mut s.generate, "Generate Lightmap UVs")
        .changed();
    if s.generate {
        let mut knob = |ui: &mut egui::Ui, label: &str, value: &mut f32, max: f32| {
            ui.horizontal(|ui| {
                ui.label(label);
                let r = ui.add(egui::DragValue::new(value).speed(0.5).ranged(0.0..=max));
                commit |= r.drag_stopped() || (r.changed() && !r.dragged());
            });
        };
        knob(ui, "Hard Angle:", &mut s.hard_angle, 180.0);
        knob(ui, "Pack Margin:", &mut s.pack_margin, 64.0);
    }
    if commit {
        let set = rusty_edit::asset_instance::set_lightmap_uv_settings(scene, path, s);
        crate::report::failed("Generate Lightmap UVs", set);
    } else if s != stored {
        let kept = rusty_asset::sidecar::set_lightmap_uvs(source, s);
        crate::report::failed("Generate Lightmap UVs", kept);
    }
}

fn draw_mesh_lods(ui: &mut egui::Ui, scene: &mut Scene, path: &str) {
    let stored = rusty_asset::sidecar::load(Path::new(path)).unwrap_or_default();
    let mut on = stored.generate_mesh_lods;
    if ui.checkbox(&mut on, "Generate Mesh LODs").changed() {
        let set = rusty_edit::asset_instance::set_generate_mesh_lods(scene, path, on);
        crate::report::failed("Generate Mesh LODs", set);
    }
}

fn draw_sub_objects(ui: &mut egui::Ui, path: &str) {
    let mut settings = match rusty_asset::sidecar::load(Path::new(path)) {
        Ok(s) if !s.sub_objects.is_empty() => s,
        _ => {
            // lint: allow(dropped-result) drawn every frame until the sidecar lists sub-objects, so a failure would repeat each frame; Instantiate says it
            let _ = rusty_asset::import_and_sync_sidecar(Path::new(path));
            rusty_asset::sidecar::load(Path::new(path)).unwrap_or_default()
        }
    };
    let ids = settings.sub_objects.clone();

    ui.heading(format!("Sub-Objects ({})", ids.len()));
    ui.add_space(5.0);
    if ids.is_empty() {
        ui.colored_label(
            crate::theme::from_ui(ui).text_secondary,
            "No importable sub-meshes found.",
        );
    } else {
        let mut changed = false;
        for id in &ids {
            changed |= sub_object_row(ui, path, &mut settings.colliders, &ids, id);
        }
        if changed {
            let saved = rusty_asset::sidecar::save(Path::new(path), &settings);
            crate::report::failed("Sub-object colliders", saved);
        }
    }
    ui.add_space(10.0);
    ui.separator();
    ui.add_space(5.0);
}

fn sub_object_row(
    ui: &mut egui::Ui,
    path: &str,
    colliders: &mut std::collections::BTreeMap<String, SubObjectCollider>,
    ids: &[String],
    id: &str,
) -> bool {
    let stored = colliders.get(id).cloned();
    let mut generate = stored.is_some();
    let mut convex = stored.as_ref().is_some_and(|c| c.kind.is_convex());
    let mut mesh = stored.as_ref().and_then(|c| c.mesh.clone());

    ui.horizontal(|ui| {
        let file = std::path::Path::new(path)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(path);
        ui.label(format!("• {file}::{id}"));
        ui.checkbox(&mut generate, "Mesh Collider");
        if generate {
            egui::ComboBox::from_id_salt(format!("mesh_collider_kind_{id}"))
                .selected_text(if convex { "Convex" } else { "Trimesh" })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut convex, false, "Trimesh");
                    ui.selectable_value(&mut convex, true, "Convex");
                });
        }
    });
    // Its own line: the row above is already as wide as a narrow inspector.
    if generate {
        ui.horizontal_wrapped(|ui| {
            ui.add_space(12.0);
            ui.label("Collision mesh");
            collision_mesh_combo(ui, &mut mesh, colliders, ids, id);
        });
    }

    let kind = if convex {
        MeshColliderKind::Convex
    } else {
        MeshColliderKind::TriMesh
    };
    let new = generate.then_some(SubObjectCollider { kind, mesh });
    if stored == new {
        return false;
    }
    match new {
        Some(entry) => {
            colliders.insert(id.to_string(), entry);
        }
        None => {
            colliders.remove(id);
        }
    }
    true
}

fn collision_mesh_combo(
    ui: &mut egui::Ui,
    mesh: &mut Option<String>,
    colliders: &std::collections::BTreeMap<String, SubObjectCollider>,
    ids: &[String],
    id: &str,
) {
    let offered = |o: &&String| *o != id && !rusty_asset::sidecar::closes_loop(colliders, id, o);
    egui::ComboBox::from_id_salt(format!("mesh_collider_mesh_{id}"))
        .selected_text(mesh.as_deref().unwrap_or("Own mesh"))
        .show_ui(ui, |ui| {
            ui.selectable_value(mesh, None, "Own mesh");
            for other in ids.iter().filter(offered) {
                ui.selectable_value(mesh, Some(other.clone()), other);
            }
        })
        .response
        .on_hover_text(
            "The sub-object this collider builds from: one chosen here is no longer drawn",
        );
    if let Some(other) = mesh {
        ui.weak(format!("{other} is not drawn"));
    }
}

fn instantiate(editor: &mut EditorUi, scene: &mut Scene, path: &str) {
    let imported = rusty_asset::import_and_sync_sidecar(Path::new(path));
    let Some(asset) = crate::report::failed("Instantiate into Scene", imported) else {
        return;
    };
    let root = rusty_edit::authoring::instantiate_model(scene, path, &asset, glam::Vec3::ZERO);
    editor.selected_entity_id = Some(root);
    editor.selected_asset_path = None;
}

#[cfg(test)]
#[path = "model_material_tests.rs"]
mod model_material_tests;
