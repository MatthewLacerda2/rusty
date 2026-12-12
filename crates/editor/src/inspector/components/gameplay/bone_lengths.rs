//! The Animator card's *Bone Lengths*: one factor per bone of the skeleton, through the same
//! op as `Animator.SetBoneLength`, so the rest pose moves as the value drags.

use rusty_components::AnimatorComponent;
use rusty_scene::skeleton::set_bone_length;

use crate::widgets::DragRange;

pub(super) fn draw_bone_lengths(
    ui: &mut egui::Ui,
    world: &mut rusty_ecs::World,
    id: u32,
    anim: &AnimatorComponent,
) {
    let Some(names) = world
        .mesh(id)
        .and_then(|m| m.skin.as_ref().map(|s| s.names.clone()))
    else {
        return;
    };
    let set = anim.bone_lengths.iter().count();
    let title = format!("Bone Lengths ({set} set)");
    egui::CollapsingHeader::new(title)
        .id_salt(("bone_lengths", id))
        .show(ui, |ui| {
            for bone in names {
                let mut factor = anim.bone_lengths.get(&bone);
                ui.horizontal(|ui| {
                    ui.label(&bone);
                    let drag = egui::DragValue::new(&mut factor)
                        .speed(0.01)
                        .ranged(0.01..=100.0);
                    if ui.add(drag).changed() {
                        let set = set_bone_length(world, id, &bone, factor);
                        crate::report::failed("Bone Length", set);
                    }
                });
            }
        });
}
