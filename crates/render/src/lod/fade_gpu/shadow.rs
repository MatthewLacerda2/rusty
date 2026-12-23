use glam::Vec3;

use super::fixture::fade_from;
use crate::gpu::pipelines::surface::cut_depth_tests::{ground_halves, slab_yard};
use crate::test_gpu::headless_or_skip;
use rusty_components::{LodFadeMode, LodGroupComponent, LodLevel, RenderMode, ShadowCasting};
use rusty_scene::Camera;

/// The camera is drawn no caster, only its shadow, whose group fades to nothing.
#[test]
fn gpu_a_fading_caster_drops_its_share_of_the_shadow() {
    let Some(mut r) = headless_or_skip(32, 32) else {
        return;
    };
    let mut shade = |left: Option<f32>, cutout: bool| {
        let (mut scene, slab) = slab_yard(None);
        scene.world.mesh_mut(slab).unwrap().cast_shadows = ShadowCasting::ShadowsOnly;
        if cutout {
            let key = scene.ensure_material_key(slab).unwrap();
            scene.materials.get_mut(&key).unwrap().render_mode = RenderMode::Cutout;
        }
        let group = scene.add_entity("Group".to_string());
        let level = LodLevel {
            renderers: vec![slab],
            ..Default::default()
        };
        let lod = LodGroupComponent {
            levels: vec![level],
            fade_mode: LodFadeMode::CrossFade,
            ..Default::default()
        };
        scene.world.set_lod_group(group, Some(lod));
        // `ground_at`'s two cameras stand as far from the origin.
        let from = Vec3::new(1.5, 1.5, -0.8).length();
        let fov = Camera::new(Vec3::ZERO, 0.0, 0.0).fov;
        match left {
            Some(left) => fade_from(&mut scene, group, (from, fov), left),
            None => _ = scene.world.set_active(slab, false),
        }
        ground_halves(&mut r, &scene)[0]
    };
    let (open, full) = (shade(None, false), shade(Some(2.0), false));
    assert!(full + 40.0 < open, "control: {full} shaded, {open} open");
    for cutout in [false, true] {
        let [some, most] = [0.25, 0.75].map(|left| shade(Some(left), cutout));
        eprintln!("[lod fade] ground: open {open}, a quarter {some}, most {most}, full {full}");
        assert!(full + 5.0 < most && most + 10.0 < some && some + 5.0 < open);
    }
}
