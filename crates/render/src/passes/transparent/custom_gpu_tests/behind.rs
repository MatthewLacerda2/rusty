use glam::Vec3;
use rusty_components::{MaterialAsset, RenderMode};

use crate::test_gpu::ssil;

use super::{paned, renderer, shot, side, slab, worn};

#[test]
fn gpu_scene_behind_shows_the_neighbouring_opaque_pixel_and_asks_for_the_copy() {
    let Some(mut r) = renderer("behind") else {
        return;
    };
    let (mut scene, id) = paned(worn(Some("shift"), RenderMode::Transparent));
    let (px, copies) = shot(&mut r, &scene);
    let [red, green, _] = side(&px, false);
    assert!(
        green > 100 && red < green / 4,
        "the red half shows green: {red} {green}"
    );
    let [_, edge, _] = side(&px, true);
    assert!(
        (edge - green).abs() <= 1,
        "past the edge shows the edge: {edge} {green}"
    );
    assert_eq!(copies, 1);

    let pane = scene.materials.get_mut("Pane").unwrap();
    pane.shader_params = [("custom.dim".to_owned(), vec![0.2])].into();
    let [_, dim, _] = side(&shot(&mut r, &scene).0, false);
    assert!(
        dim > 10 && dim < green - 20,
        "a value set in place keeps the copy: {dim}"
    );

    scene.materials.get_mut("Pane").unwrap().render_mode = RenderMode::Opaque;
    let (px, copies) = shot(&mut r, &scene);
    assert_eq!(
        (side(&px, false), copies),
        ([0; 3], 0),
        "opaque: black, and no copy"
    );
    scene.materials.get_mut("Pane").unwrap().render_mode = RenderMode::Transparent;
    scene.world.transform_mut(id).unwrap().position.z = 50.0;
    assert_eq!(shot(&mut r, &scene).1, 0, "behind the camera");
    let (plain, _) = paned(worn(Some("plain"), RenderMode::Transparent));
    assert_eq!(
        shot(&mut r, &plain).1,
        0,
        "a function that reads no scene behind"
    );
}

/// SSIL lends the opaque pass's copy slot its own picture.
#[test]
fn gpu_an_opaque_surface_sees_black_behind_it_with_ssil_on_too() {
    let Some(mut r) = renderer("ssil") else {
        return;
    };
    let (mut scene, _) = ssil::scene(ssil::on(4.0), 30.0);
    let at = Vec3::new(-1.0, 0.8, -3.5);
    let look = MaterialAsset {
        shader_params: [("custom.dim".to_owned(), vec![50.0])].into(),
        ..worn(Some("shift"), RenderMode::Opaque)
    };
    slab(&mut scene, "Own", (at, Vec3::splat(0.6)), look);
    let px = ssil::settled(&mut r, &scene, 4);
    let shown = ssil::patch_at(&px, at, 0.0);
    assert!(shown.into_iter().all(|c| c <= 2.0), "{shown:?}");
}
