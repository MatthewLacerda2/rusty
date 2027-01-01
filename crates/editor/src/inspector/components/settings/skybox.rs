//! The panorama's exposure, rotation and tint, each written through its
//! `authoring::environment` op, the one `Lighting.Set*` calls. Shown while a panorama is set: the
//! procedural sky reads none of them.

use crate::widgets::edit_rgb;
use glam::Vec3;

use rusty_edit::authoring::environment as env_ops;
use rusty_scene::{Scene, SkyboxSettings};

pub(super) fn draw(ui: &mut egui::Ui, scene: &mut Scene) {
    type Op = fn(&mut SkyboxSettings, f32);
    let before = scene.skybox;
    let skybox = &mut scene.skybox;
    // Unity's ranges.
    let sliders: [(&str, f32, std::ops::RangeInclusive<f32>, Op); 2] = [
        (
            "Exposure",
            before.exposure,
            0.0..=8.0,
            env_ops::set_skybox_exposure,
        ),
        (
            "Rotation",
            before.rotation,
            0.0..=360.0,
            env_ops::set_skybox_rotation,
        ),
    ];
    for (label, mut value, range, op) in sliders {
        let slider = crate::widgets::slider(&mut value, range).text(label);
        if ui.add(slider).changed() {
            op(skybox, value);
        }
    }
    ui.horizontal(|ui| {
        ui.label("Tint:");
        let mut rgb = before.tint.to_array();
        if edit_rgb(ui, &mut rgb) {
            env_ops::set_skybox_tint(skybox, Vec3::from_array(rgb));
        }
    });
}
