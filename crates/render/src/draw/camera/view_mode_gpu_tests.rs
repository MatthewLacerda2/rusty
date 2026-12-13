use super::view_mode_gpu_fixture::{centre, near, shot, srgb, wall, ALBEDO, RES};
use rusty_scene::view_mode::VIEW_MODES;

#[test]
fn gpu_each_channel_reads_as_its_value_past_the_post_stack() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let (mut scene, cam) = wall();
    let cam = Some(cam);
    let shaded = shot(&mut r, &mut scene, cam, "Shaded");
    near(
        shot(&mut r, &mut scene, cam, "Albedo"),
        srgb(ALBEDO),
        "Albedo",
    );
    near(
        shot(&mut r, &mut scene, cam, "Metallic"),
        [64; 3],
        "Metallic 0.25",
    );
    near(
        shot(&mut r, &mut scene, cam, "Roughness"),
        [153; 3],
        "Roughness 0.6",
    );
    near(
        shot(&mut r, &mut scene, cam, "Normals"),
        [128, 128, 255],
        "+Z normal",
    );
    near(
        shot(&mut r, &mut scene, cam, "Emissive"),
        srgb([0.0, 0.5, 0.0]),
        "Emissive",
    );
    let flat_ambient = [255, 102, 26];
    near(
        shot(&mut r, &mut scene, cam, "IndirectSource"),
        flat_ambient,
        "no bake: flat ambient",
    );
    assert_ne!(
        shaded,
        srgb(ALBEDO),
        "Shaded is lit and graded, not the albedo"
    );
    assert_eq!(
        shot(&mut r, &mut scene, cam, "Shaded"),
        shaded,
        "back to Shaded"
    );
}

#[test]
fn gpu_direct_and_indirect_add_up_to_lighting_on_white() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let (mut scene, cam) = wall();
    let cam = Some(cam);
    let decode = |c: [u8; 3]| c.map(rusty_core::color::srgb_to_linear);
    let direct = decode(shot(&mut r, &mut scene, cam, "DirectOnly"));
    let indirect = decode(shot(&mut r, &mut scene, cam, "IndirectOnly"));
    let both = decode(shot(&mut r, &mut scene, cam, "LightingOnly"));
    assert!(
        direct[0] > indirect[0] && indirect[0] > 0.0,
        "{direct:?} {indirect:?}"
    );
    for k in 0..3 {
        let sum = (direct[k] + indirect[k]).min(1.0);
        // 0.02 and 0.05 (linear): hold on lavapipe; not yet run on a desktop GPU.
        assert!(
            (sum - both[k]).abs() < 0.02,
            "channel {k}: {sum} vs {}",
            both[k]
        );
        // White and non-metal: a grey surface, whatever the red albedo.
        assert!(
            (both[k] - both[0]).abs() < 0.05,
            "white, not tinted: {both:?}"
        );
    }
}

#[test]
fn gpu_a_mode_draws_only_on_the_camera_it_is_set_on() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let (mut scene, cam) = wall();
    let shaded = centre(&mut r, &scene);
    // The free view camera's mode: the game view shows the camera entity, so nothing changes.
    let free = shot(&mut r, &mut scene, None, "Normals");
    assert_eq!(
        free, shaded,
        "the free camera's mode stays off the entity's view"
    );
    near(
        shot(&mut r, &mut scene, Some(cam), "Normals"),
        [128, 128, 255],
        "the entity's",
    );
    assert_eq!(VIEW_MODES.len(), rusty_scene::view_mode::names().len());
}
