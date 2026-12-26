//! The `"SurfaceCache"` view mode.

use super::*;
use crate::postfx::effects::surface_cache::KEEP;
use rusty_scene::view_mode::ViewMode;

fn shot(r: &mut Renderer, view: &mut RenderView, scene: &mut Scene, n: u32) -> Vec<u8> {
    let cam = scene.find_entity_by_name("Camera");
    let mode = ViewMode::parse("SurfaceCache").unwrap();
    scene.cameras.view_modes.set(cam, mode);
    let eye = ssil::eye(0.0);
    frames(r, view, scene, &eye, n - 1);
    ssil::draw(r, view, scene, &eye)
}

#[test]
fn gpu_the_view_mode_shows_the_patches_light_and_grey_without_one() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut scene = walled().0;
    let mut view = ssil::view(&r);
    let on = shot(&mut r, &mut view, &mut scene, SETTLED);
    let floor = Vec3::new(0.0, 0.0, -5.5);
    let [red, green, blue] = ssil::patch(&on, floor);
    assert!(
        red > 0.5 && red > 4.0 * green.max(blue),
        "{red} {green} {blue}"
    );
    switch(&mut scene, false);
    let off = shot(&mut r, &mut view, &mut scene, 2);
    let [red, green, blue] = ssil::patch(&off, floor);
    assert!(red > 0.0 && red == green && green == blue, "a dark grey");
    assert!(red < 0.5, "{red} over 15 pixels");
}

#[test]
fn gpu_the_view_mode_shows_no_patch_past_its_keep() {
    let Some(mut r) = renderer() else {
        return;
    };
    let (mut scene, sun) = walled();
    let mut view = ssil::view(&r);
    let red = |shot: &[u8]| {
        let red = |px: &&[u8]| px[0] > px[1].max(px[2]).saturating_add(8);
        shot.chunks_exact(4).filter(red).count()
    };
    // The wall's rays would keep the floor's.
    BOUNCES.set(1.0);
    let lit = red(&shot(&mut r, &mut view, &mut scene, SETTLED));
    assert!(lit > 200, "{lit} red pixels");
    frames(&mut r, &mut view, &scene, &away(), KEEP + 1);
    scene.world.set_light(sun, None);
    // One frame asks for a few of them only: the rest are held by nothing.
    let back = red(&shot(&mut r, &mut view, &mut scene, 1));
    BOUNCES.set(3.0);
    assert_eq!(back, 0, "pixels of light put out");
}
