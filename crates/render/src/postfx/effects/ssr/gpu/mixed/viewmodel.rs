//! The viewmodel stack under *Mixed*: a gun only the overlay camera draws is in no ray.

use glam::Vec3;

use super::super::fixture::MIRROR;
use super::{red_share, room, shot};
use rusty_components::CameraComponent;
use rusty_scene::ClearFlags;

const VIEWMODEL: u8 = 5;

#[test]
fn gpu_mixed_reflects_a_mover_only_while_the_base_camera_draws_its_layer() {
    let Some(mut r) = super::super::fixture::renderer() else {
        return;
    };
    let mut scene = room(MIRROR, false, |_| {});
    let gun = scene.find_entity_by_name("Cube").unwrap();
    scene.world.set_layer(gun, VIEWMODEL);
    // Far off, so its own picture shows no red.
    let overlay = scene.add_entity("ViewmodelCamera".to_string());
    scene.world.transform_mut(overlay).unwrap().position = 500.0 * Vec3::X;
    let lens = CameraComponent {
        render_order: 1,
        clear_flags: ClearFlags::DepthOnly,
        culling_mask: 1 << VIEWMODEL,
        ..Default::default()
    };
    scene.world.set_camera(overlay, Some(lens));
    let base = scene.find_entity_by_name("Camera").unwrap();
    // Back and forth in one scene: a mask changed in play is followed.
    for (mask, seen) in [(!(1 << VIEWMODEL), false), (u32::MAX, true)].repeat(2) {
        scene.world.camera_mut(base).unwrap().culling_mask = mask;
        let share = red_share(&shot(&mut r, &scene));
        assert!(
            if seen { share > 0.5 } else { share < 0.02 },
            "{mask:#x}: {share}"
        );
    }
}
