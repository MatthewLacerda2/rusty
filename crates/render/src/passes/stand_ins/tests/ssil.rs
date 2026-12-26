use super::*;
use rusty_components::{CameraComponent, Ssil, Ssr};
use rusty_scene::create::default_post_processing;

/// One bounce, so the alpha is the share itself; ambient light alone, so it is 0.
#[test]
fn gpu_a_stand_in_leaves_ssil_its_share_in_every_target_set() {
    let Some(mut r) = renderer() else { return };
    for (blur, ssr) in [(false, false), (true, false), (false, true)] {
        let mut scene = dark();
        scene.ambient_intensity = 1.0;
        let cam = scene.add_entity("Camera".to_string());
        let lens = CameraComponent {
            motion_blur_active: blur,
            ..Default::default()
        };
        scene.world.set_camera(cam, Some(lens));
        let mut volume = default_post_processing();
        volume.ssr = Ssr {
            active: ssr,
            ..Default::default()
        };
        volume.ssil = Ssil {
            active: true,
            bounces: 1,
            ..Default::default()
        };
        scene.world.set_post_processing(cam, Some(volume));
        let town = Town::spoilt(scene, &[block(AHEAD)], |_| {});
        let mut view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, RES, RES);
        let out = view.color_target_view().expect("a target");
        r.render(&mut view, &town.scene, &eye(), &out, false);
        assert_eq!(r.frame_counters.stand_ins, 1);
        let hdr = &view.post_fx.scene_hdr.texture;
        let px = readback::read_texture_bytes(&r.device, &r.queue, hdr, (RES, RES), 8);
        let at = ((RES / 2 * RES + RES / 2) * 8) as usize;
        let lane =
            |i| rusty_core::color::f16_to_f32(u16::from_le_bytes([px[at + i], px[at + i + 1]]));
        assert!(lane(0) > 0.0, "it is lit");
        assert_eq!(lane(6), 0.0, "blur {blur}, SSR {ssr}");
    }
}
