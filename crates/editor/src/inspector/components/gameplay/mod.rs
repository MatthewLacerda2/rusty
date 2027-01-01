use crate::inspector::components::card::remove_component;
use egui_phosphor::regular as icon;
use rusty_edit::authoring::ComponentKind;
use std::path::Path;

mod ai_perception;
mod bone_lengths;
mod breakable;
mod character_controller;
mod collider;
mod joint;
mod nav;
mod offmesh_link;
pub(in crate::inspector::components) mod physics;

pub use ai_perception::draw_ai_perception;
pub use breakable::draw_breakable;
pub use character_controller::draw_character_controller;
pub use collider::{commit_abandoned as commit_abandoned_collider, draw_collider};
pub use joint::draw_joint;
pub use nav::{draw_nav_agent, draw_nav_mesh_modifier, draw_nav_modifier, draw_nav_obstacle};
pub use offmesh_link::draw_offmesh_link;
pub use physics::draw_rigidbody;

use crate::inspector::components::card::component_card;
use crate::theme;
use rusty_edit::authoring::animator as animator_ops;

/// The body cards, in inspector order: RigidBody, Joint, CharacterController, Breakable.
pub fn draw_bodies(ui: &mut egui::Ui, world: &mut rusty_ecs::World, id: u32) {
    draw_rigidbody(ui, world, id);
    draw_joint(ui, world, id);
    draw_character_controller(ui, world, id);
    draw_breakable(ui, world, id);
}

pub fn draw_navigation(ui: &mut egui::Ui, world: &mut rusty_ecs::World, id: u32) {
    draw_nav_agent(ui, world, id);
    draw_nav_obstacle(ui, world, id);
    draw_offmesh_link(ui, world, id);
    draw_nav_modifier(ui, world, id);
    draw_nav_mesh_modifier(ui, world, id);
    draw_ai_perception(ui, world, id);
}

/// Drawn from a copy, written back only on a change.
pub fn draw_script(ui: &mut egui::Ui, world: &mut rusty_ecs::World, id: u32) {
    let mut remove_index: Option<usize> = None;
    let Some(shown) = world.scripts(id).map(|s| s.clone()) else {
        return;
    };
    let mut scripts = shown.clone();
    for (i, script) in scripts.iter_mut().enumerate() {
        let mut remove = false;
        component_card(ui, icon::SCROLL, "Lua Script", Some(&mut remove), |ui| {
            ui.horizontal(|ui| {
                ui.text_edit_singleline(&mut script.path);
            });
            let t = theme::from_ui(ui);
            if Path::new(&script.path).exists() {
                ui.colored_label(
                    t.accent,
                    format!("{}  Loaded and ready to run", icon::CHECK_CIRCLE),
                );
            } else {
                ui.colored_label(
                    t.danger,
                    format!("{}  File not found!", icon::WARNING_CIRCLE),
                );
            }
            crate::inspector::components::script_fields::draw_script_fields(ui, script);
        });
        if remove {
            remove_index = Some(i);
        }
    }
    if let Some(i) = remove_index {
        scripts.remove(i);
    }
    if scripts != shown {
        if let Some(mut live) = world.scripts_mut(id) {
            *live = scripts;
        }
    }
}

pub fn draw_animator(ui: &mut egui::Ui, world: &mut rusty_ecs::World, id: u32) {
    let Some(anim) = world.animator(id).map(|a| a.clone()) else {
        return;
    };
    let mut remove = false;
    component_card(
        ui,
        icon::PERSON_SIMPLE_RUN,
        "Animator",
        Some(&mut remove),
        |ui| animator_card_body(ui, world, id, &anim),
    );
    if remove {
        remove_component(world, id, ComponentKind::Animator);
    }
}

fn animator_card_body(
    ui: &mut egui::Ui,
    world: &mut rusty_ecs::World,
    id: u32,
    anim: &rusty_components::AnimatorComponent,
) {
    let mut clip = anim.base.current_clip.clone();
    ui.horizontal(|ui| {
        ui.label("Clip:");
        if ui.text_edit_singleline(&mut clip).changed() {
            if let Some(mut a) = world.animator_mut(id) {
                animator_ops::set_clip(&mut a, clip);
            }
        }
    });
    let mut speed = anim.speed;
    ui.horizontal(|ui| {
        ui.label("Speed:");
        if ui
            .add(egui::DragValue::new(&mut speed).speed(0.05))
            .changed()
        {
            if let Some(mut a) = world.animator_mut(id) {
                animator_ops::set_speed(&mut a, speed);
            }
        }
    });
    let mut is_playing = anim.is_playing;
    if ui.checkbox(&mut is_playing, "Is Playing").changed() {
        if let Some(mut a) = world.animator_mut(id) {
            animator_ops::set_playing(&mut a, is_playing);
        }
    }
    let mut freeze = anim.freeze;
    if ui.checkbox(&mut freeze, "Freeze").changed() {
        if let Some(mut a) = world.animator_mut(id) {
            animator_ops::set_freeze(&mut a, freeze);
        }
    }
    let mut loop_clip = anim.base.loop_clip;
    if ui.checkbox(&mut loop_clip, "Loop").changed() {
        if let Some(mut a) = world.animator_mut(id) {
            animator_ops::set_looping(&mut a, loop_clip);
        }
    }
    draw_root_motion(ui, world, id, anim);
    bone_lengths::draw_bone_lengths(ui, world, id, anim);
    draw_graph(ui, world, id, anim);
    draw_parameters(ui, anim);
}

/// Unity's *Apply Root Motion* toggle, the bone it reads and its two *Bake Into Pose* switches,
/// through the same `authoring::animator` ops as `Animator.SetApplyRootMotion` / `SetRootBone` /
/// `SetBakeRotationIntoPose` / `SetBakePositionXZIntoPose`.
fn draw_root_motion(
    ui: &mut egui::Ui,
    world: &mut rusty_ecs::World,
    id: u32,
    anim: &rusty_components::AnimatorComponent,
) {
    let mut apply = anim.apply_root_motion;
    if ui.checkbox(&mut apply, "Apply Root Motion").changed() {
        if let Some(mut a) = world.animator_mut(id) {
            animator_ops::set_apply_root_motion(&mut a, apply);
        }
    }
    let mut bone = anim.root_bone.clone();
    ui.horizontal(|ui| {
        ui.label("Root Bone:")
            .on_hover_text("Empty: the skeleton's first root joint");
        if ui.text_edit_singleline(&mut bone).changed() {
            if let Some(mut a) = world.animator_mut(id) {
                animator_ops::set_root_bone(&mut a, bone);
            }
        }
    });
    let mut rotation = anim.bake_rotation_into_pose;
    if ui
        .checkbox(&mut rotation, "Bake Rotation Into Pose")
        .on_hover_text(
            "Root Transform Rotation: the turn stays in the pose, the entity never turns",
        )
        .changed()
    {
        if let Some(mut a) = world.animator_mut(id) {
            animator_ops::set_bake_rotation_into_pose(&mut a, rotation);
        }
    }
    let mut position = anim.bake_position_xz_into_pose;
    if ui
        .checkbox(&mut position, "Bake Position (XZ) Into Pose")
        .on_hover_text(
            "Root Transform Position (XZ): the travel stays in the pose; the entity still turns with the clip, and a NavMeshAgent walks itself",
        )
        .changed()
    {
        if let Some(mut a) = world.animator_mut(id) {
            animator_ops::set_bake_position_xz_into_pose(&mut a, position);
        }
    }
}

/// The animation-graph reference: the `.animgraph` path driving this
/// animator, the auto-evaluation toggle, and (read-only) the active graph state.
fn draw_graph(
    ui: &mut egui::Ui,
    world: &mut rusty_ecs::World,
    id: u32,
    anim: &rusty_components::AnimatorComponent,
) {
    ui.separator();
    let mut graph = anim.graph.clone().unwrap_or_default();
    ui.horizontal(|ui| {
        ui.label("Graph:");
        if ui.text_edit_singleline(&mut graph).changed() {
            if let Some(mut a) = world.animator_mut(id) {
                animator_ops::set_graph(&mut a, (!graph.is_empty()).then_some(graph));
            }
        }
    });
    if anim.graph.is_none() {
        return;
    }
    let mut enabled = anim.graph_enabled;
    if ui.checkbox(&mut enabled, "Graph enabled").changed() {
        if let Some(mut a) = world.animator_mut(id) {
            animator_ops::set_graph_enabled(&mut a, enabled);
        }
    }
    if let Some(node) = &anim.base.current_node {
        ui.label(format!("State: {node}"));
    }
}

fn draw_parameters(ui: &mut egui::Ui, anim: &rusty_components::AnimatorComponent) {
    if anim.parameters.is_empty() {
        return;
    }
    ui.separator();
    ui.label("Parameters (set via Animator.Set*):");
    for (name, value) in &anim.parameters {
        ui.label(format!("    {name}: {value}"));
    }
}

impl crate::inspector::components::add::AddEntry for rusty_components::AnimatorComponent {
    const CATEGORY: crate::inspector::components::add::Category =
        crate::inspector::components::add::Category::Animation;
    const LABEL: &'static str = "Animator Component";
}
