use crate::widgets::edit_rgb;
use egui_phosphor::regular as icon;

use super::card::{component_card, remove_component};
use super::particles::widgets::combo;
use crate::widgets::DragRange;
use rusty_asset::mesh_lods::MAX_LEVELS;
use rusty_components::mesh::primitives::MAX_PLANE_SUBDIVISIONS;
use rusty_components::{MeshComponent, ReceiveGi, ShadowCasting};
use rusty_edit::authoring::rendering::mesh as mesh_ops;
use rusty_edit::authoring::ComponentKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkinTool {
    Hitboxes,
    Ragdoll,
}

fn source_label(mesh: &rusty_components::MeshComponent) -> String {
    match rusty_scene::mesh_library::scene_mesh_name(mesh) {
        Some(name) => format!("Scene mesh: {name}"),
        None => format!("Type: {} primitive", mesh.primitive_type),
    }
}

pub fn draw_mesh(
    ui: &mut egui::Ui,
    world: &mut rusty_ecs::World,
    id: u32,
    skin_tool: &mut Option<SkinTool>,
) {
    if !world.has_mesh(id) {
        return;
    }
    let mut remove = false;
    let mut subdivide = None;
    let mut casting = None;
    let mut culling = None;
    let mut mesh_lod = None;
    let mut lightmap_scale = None;
    let mut receive = None;
    let mut rays = None;
    component_card(ui, icon::CUBE, "Mesh Filter", Some(&mut remove), |ui| {
        if let Some(mesh) = world.mesh(id) {
            ui.label(source_label(&mesh));
            if mesh.primitive_type == "Plane" {
                subdivide = draw_subdivisions(ui, mesh.subdivisions);
            }
            let mut mode = mesh.cast_shadows;
            let modes = ShadowCasting::ALL.map(|m| (m, m.name()));
            if combo(ui, "Cast Shadows", &mut mode, &modes) {
                casting = Some(mode);
            }
            culling = draw_culling(ui, mesh.max_draw_distance, mesh.min_screen_size);
            mesh_lod = draw_mesh_lod(ui, &mesh);
            receive = draw_receive_gi(ui, mesh.receive_gi);
            lightmap_scale = draw_scale_in_lightmap(ui, mesh.scale_in_lightmap);
            rays = draw_ray_mesh(ui, &mesh);
            ui.label(format!(
                "Geometry: {} verts | {} indices",
                mesh.vertices.len(),
                mesh.indices.len()
            ));
            if mesh.skin.is_some() {
                draw_skin_tools(ui, skin_tool);
            }
        }
    });
    apply_shape(world, id, subdivide, casting, culling);
    apply_mesh_lod(world, id, mesh_lod);
    apply_lighting(world, id, receive, lightmap_scale);
    if let Some((name, color)) = rays {
        edit_mesh(world, id, |mesh| {
            mesh_ops::set_ray_mesh(mesh, &name);
            mesh_ops::set_ray_mesh_color(mesh, color);
        });
    }
    if remove {
        remove_component(world, id, ComponentKind::Mesh);
    }
}

/// *Max Draw Distance* in metres, a metre a point; *Min Screen Size* as a fraction of
/// screen height, a thousandth a point, since useful sizes sit near 0.01-0.02. 0 is off.
fn draw_culling(ui: &mut egui::Ui, distance: f32, size: f32) -> Option<(f32, f32)> {
    let (mut d, mut s) = (distance, size);
    let changed = drag_row(ui, "Max Draw Distance", &mut d, 1.0, 0.0..=f32::MAX)
        | drag_row(ui, "Min Screen Size", &mut s, 0.001, 0.0..=1.0);
    changed.then_some((d, s))
}

fn draw_mesh_lod(ui: &mut egui::Ui, mesh: &MeshComponent) -> Option<(i32, f32)> {
    let (mut level, mut bias) = (mesh.force_mesh_lod, mesh.mesh_lod_bias);
    let levels = MeshComponent::PICKED_LOD..=MAX_LEVELS as i32;
    let forced = ui.horizontal(|ui| {
        ui.label("Force Mesh LOD").on_hover_text(
            "The generated level every camera and shadow draws, 0 the full mesh; \
             -1 lets each camera pick",
        );
        let drag = egui::DragValue::new(&mut level).speed(0.05).ranged(levels);
        ui.add(drag).changed()
    });
    let changed = forced.inner | drag_row(ui, "Mesh LOD Bias", &mut bias, 0.01, 0.0..=f32::MAX);
    changed.then_some((level, bias))
}

fn drag_row(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut f32,
    speed: f64,
    range: std::ops::RangeInclusive<f32>,
) -> bool {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.add(egui::DragValue::new(value).speed(speed).ranged(range))
            .changed()
    })
    .inner
}

fn apply_shape(
    world: &mut rusty_ecs::World,
    id: u32,
    subdivide: Option<u32>,
    casting: Option<ShadowCasting>,
    culling: Option<(f32, f32)>,
) {
    if let Some(n) = subdivide {
        edit_mesh(world, id, |mesh| {
            // lint: allow(dropped-result) the drag's range and the Plane-only row leave the op nothing to refuse
            let _ = mesh_ops::set_subdivisions(mesh, n);
        });
    }
    if let Some(mode) = casting {
        edit_mesh(world, id, |mesh| mesh_ops::set_cast_shadows(mesh, mode));
    }
    if let Some((distance, size)) = culling {
        edit_mesh(world, id, |mesh| {
            mesh_ops::set_max_draw_distance(mesh, distance);
            mesh_ops::set_min_screen_size(mesh, size);
        });
    }
}

fn apply_mesh_lod(world: &mut rusty_ecs::World, id: u32, edit: Option<(i32, f32)>) {
    if let Some((level, bias)) = edit {
        edit_mesh(world, id, |mesh| {
            mesh_ops::set_force_mesh_lod(mesh, level);
            mesh_ops::set_mesh_lod_bias(mesh, bias);
        });
    }
}

fn apply_lighting(
    world: &mut rusty_ecs::World,
    id: u32,
    receive: Option<ReceiveGi>,
    scale: Option<f32>,
) {
    if let Some(gi) = receive {
        edit_mesh(world, id, |mesh| mesh_ops::set_receive_gi(mesh, gi));
    }
    if let Some(scale) = scale {
        edit_mesh(world, id, |mesh| {
            mesh_ops::set_scale_in_lightmap(mesh, scale)
        });
    }
}

/// A mutable borrow is a write (`World::writes`): taken only for a change.
fn edit_mesh(world: &mut rusty_ecs::World, id: u32, edit: impl FnOnce(&mut MeshComponent)) {
    if let Some(mut mesh) = world.mesh_mut(id) {
        edit(&mut mesh);
    }
}

/// The mesh rays hit in its place; its colour once there is one.
fn draw_ray_mesh(ui: &mut egui::Ui, mesh: &MeshComponent) -> Option<(String, [f32; 3])> {
    let mut name = mesh.ray_mesh.clone().unwrap_or_default();
    let mut color = mesh.ray_mesh_color;
    let row = ui.horizontal(|ui| {
        ui.label("Ray Mesh:").on_hover_text(
            "What ray-traced light and reflections hit in its place, never drawn: a \
             primitive, a scene mesh or a model's path::sub_object; \"None\" keeps a plant out, \
             empty gives it the engine's own",
        );
        let named = ui.text_edit_singleline(&mut name).changed();
        let colored = !name.is_empty() && edit_rgb(ui, &mut color);
        named || colored
    });
    row.inner.then_some((name, color))
}

fn draw_receive_gi(ui: &mut egui::Ui, current: ReceiveGi) -> Option<ReceiveGi> {
    let mut gi = current;
    let modes = ReceiveGi::ALL.map(|m| (m, m.name()));
    combo(ui, "Receive Global Illumination", &mut gi, &modes).then_some(gi)
}

fn draw_scale_in_lightmap(ui: &mut egui::Ui, current: f32) -> Option<f32> {
    let mut scale = current;
    let range = rusty_components::MeshComponent::SCALE_IN_LIGHTMAP;
    let drag = egui::DragValue::new(&mut scale).ranged(range).speed(0.05);
    let changed = ui
        .horizontal(|ui| {
            ui.label("Scale In Lightmap:").on_hover_text(
                "Texel density multiplier for the bake; 0 leaves the mesh to light probes",
            );
            ui.add(drag).changed()
        })
        .inner;
    (changed && scale != current).then_some(scale)
}

/// *Generate Hitboxes* and *Build Ragdoll*, deferred into `skin_tool`: both need the
/// Scene.
fn draw_skin_tools(ui: &mut egui::Ui, skin_tool: &mut Option<SkinTool>) {
    ui.horizontal(|ui| {
        let hitboxes = ui
            .button("Generate Hitboxes")
            .on_hover_text("One collider per bone, on the Hitbox layer");
        if hitboxes.clicked() {
            *skin_tool = Some(SkinTool::Hitboxes);
        }
        let ragdoll = ui
            .button("Build Ragdoll")
            .on_hover_text("A Rigidbody and Joint on each hitbox bone");
        if ragdoll.clicked() {
            *skin_tool = Some(SkinTool::Ragdoll);
        }
    });
}

/// Mid-drag the count is held in egui's memory, so the grid is rebuilt and re-uploaded
/// once, not every frame of the drag.
fn draw_subdivisions(ui: &mut egui::Ui, current: u32) -> Option<u32> {
    let held = ui.id().with("mesh_subdivisions");
    let mut n = ui.data(|d| d.get_temp::<u32>(held)).unwrap_or(current);
    let drag = egui::DragValue::new(&mut n).ranged(1..=MAX_PLANE_SUBDIVISIONS);
    let r = ui
        .horizontal(|ui| {
            ui.label("Subdivisions:")
                .on_hover_text("Quads per side: vertices for a vertex shader to move");
            ui.add(drag)
        })
        .inner;
    if r.dragged() && !r.drag_stopped() {
        ui.data_mut(|d| d.insert_temp(held, n));
        return None;
    }
    ui.data_mut(|d| d.remove::<u32>(held));
    let finished = r.drag_stopped() || r.changed();
    (finished && n != current).then_some(n)
}

impl crate::inspector::components::add::AddEntry for rusty_components::MeshComponent {
    const CATEGORY: crate::inspector::components::add::Category =
        crate::inspector::components::add::Category::Rendering;
    const LABEL: &'static str = "Mesh";
    const ICON: &'static str = egui_phosphor::regular::CUBE;
}
