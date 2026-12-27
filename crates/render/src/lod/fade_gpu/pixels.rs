use super::fixture::{fresh_frame, near, settle, Swap, DEEP};
use crate::motion::gpu_fixture::{cube, eye, view, H, W};
use crate::test_gpu::culling::{culling_or_skip, floored_or_skip};
use crate::test_gpu::headless_or_skip;
use glam::Vec3;
use rusty_components::{MaterialAsset, MaterialComponent, RenderMode};

#[test]
fn gpu_every_pixel_of_a_fade_is_one_of_the_two_levels() {
    let Some(mut r) = headless_or_skip(W, H) else {
        return;
    };
    for left in [0.25, 0.5, 0.75] {
        let share = Swap::new(left).share_of_first(&mut r);
        assert!(near(share, left), "{share} of the pixels at {left}");
    }
    for (what, mut swap) in [
        ("static", Swap::new(0.5).statics()),
        ("cutout", Swap::new(0.5).drawn_as(RenderMode::Cutout)),
        (
            "transparent",
            Swap::new(0.5).drawn_as(RenderMode::Transparent),
        ),
    ] {
        let share = swap.share_of_first(&mut r);
        assert!(near(share, 0.5), "{what}: {share}");
    }
}

/// A primed frame draws only what its depth prepass kept, so a prepass dropping other pixels
/// would leave holes.
#[test]
fn gpu_the_depth_prepass_drops_the_same_pixels() {
    let Some(mut r) = floored_or_skip(W, H) else {
        return;
    };
    let share = Swap::new(0.5).share_of_first(&mut r);
    assert!(r.frame_counters.primed_passes > 0, "control: it was primed");
    assert!(near(share, 0.5), "{share}");
}

#[test]
fn gpu_the_occlusion_cull_keeps_both_levels() {
    let Some(mut r) = culling_or_skip(W, H) else {
        return;
    };
    let mut swap = Swap::new(0.5);
    let mut v = view(&r);
    let first = settle(&mut r, &mut v, &swap.scene, &eye(0.0), 1);
    let later = settle(&mut r, &mut v, &swap.scene, &eye(0.0), 4);
    assert_eq!(first, later, "culled by its own other level");
    let share = swap.share_of_first(&mut r);
    assert!(near(share, 0.5), "{share}");
}

/// Under the instance floor a camera primes with no effect asking for it: its swap, a grate
/// before it and a block behind must not show that.
#[test]
fn gpu_priming_few_objects_moves_no_pixel_of_a_fade_or_a_cutout() {
    let Some(mut r) = headless_or_skip(W, H) else {
        return;
    };
    let holes = image::RgbaImage::from_fn(8, 8, |x, y| {
        image::Rgba([255, 255, 255, 255 * ((x / 2 + y / 2) % 2) as u8])
    });
    let name = format!("rusty_primed_grate_{}.png", std::process::id());
    let path = rusty_test_support::temp::dir().join(name);
    holes.save(&path).expect("written");
    let mut swap = Swap::new(0.5).drawn_as(RenderMode::Cutout);
    let scene = &mut swap.scene;
    cube(scene, Vec3::new(0.6, 0.0, -2.0 * DEEP));
    let grate = cube(scene, Vec3::new(0.3, 0.2, -1.3));
    scene.world.transform_mut(grate).unwrap().scale = Vec3::splat(0.4);
    let material = MaterialAsset {
        render_mode: RenderMode::Cutout,
        base_color_map: Some(path.to_string_lossy().as_ref().into()),
        emissive: [0.0, 0.0, 1.0],
        ..MaterialAsset::default()
    };
    scene.materials.insert("grate".into(), material);
    let worn = MaterialComponent::new("grate");
    scene.world.set_material(grate, Some(worn));
    for blur in [false, true] {
        for id in scene.world.ids_with_camera() {
            scene.world.camera_mut(id).unwrap().motion_blur_active = blur;
        }
        let [plain, primed] = [false, true].map(|priming| {
            r.depth_priming = priming;
            let px = fresh_frame(&mut r, scene, &eye(0.0));
            let want = u32::from(priming && r.priming_recommended);
            assert_eq!(r.frame_counters.primed_passes, want);
            px
        });
        let blue = plain.chunks(4).filter(|p| p[2] > 200).count();
        assert!((20..600).contains(&blue), "control: a grate, {blue}");
        assert!(plain == primed, "priming moved pixels, blur {blur}");
    }
    let _ = std::fs::remove_file(&path);
}
