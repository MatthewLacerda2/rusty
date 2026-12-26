//! What a patch's aimed rays look for, as `Patch::glows` tells.

use super::*;
use rusty_components::{CameraComponent, ClearFlags};

/// Of those `take` keeps, how many, and how many of them aim at a glow.
fn aiming(patches: &[Patch], take: impl Fn(&Patch) -> bool) -> [usize; 2] {
    let near: Vec<_> = patches.iter().filter(|p| take(p)).collect();
    let aim = near.iter().filter(|p| p.glows > 0.0).count();
    [near.len(), aim]
}

const GUN: u8 = 5;

/// Only the base camera's mask gathers the moving things a ray meets; any camera's, the still.
#[test]
fn gpu_a_moving_glow_only_an_overlay_camera_draws_is_not_aimed_at() {
    let Some(mut r) = renderer() else {
        return;
    };
    for (still, layer) in [(false, GUN), (false, 0), (true, GUN)] {
        let mut scene = closed(0.0, Vec3::new(6.0, 3.0, 6.0), [0.5; 3]);
        let sight = (Vec3::new(0.0, 1.0, 0.0), Vec3::splat(0.1));
        let sight = ssil::block(&mut scene, "sight", sight, BLACK);
        scene.materials.get_mut("sight").unwrap().emissive = [4.0; 3];
        scene.world.set_static(sight, still);
        scene.world.set_layer(sight, layer);
        let base = scene.find_entity_by_name("Camera").unwrap();
        scene.world.camera_mut(base).unwrap().culling_mask = !(1 << GUN);
        let gun = scene.add_entity("Gun Camera".to_string());
        let camera = CameraComponent {
            culling_mask: 1 << GUN,
            clear_flags: ClearFlags::DepthOnly,
            render_order: 1,
            ..CameraComponent::default()
        };
        scene.world.set_camera(gun, Some(camera));
        let eye = Camera::new(Vec3::new(2.5, 1.5, 2.5), -135.0, -10.0);
        let mut view = ssil::view(&r);
        frames(&mut r, &mut view, &scene, &eye, 8);
        let [all, aim] = aiming(&patches(&r, &view), |p| p.faces(Vec3::Y) && p.at().y < 0.1);
        eprintln!("[surface cache] still {still}, layer {layer}: {aim} of {all} aim at it");
        assert!(all > 20, "{all} patches on the floor");
        assert_eq!(aim > 0, still || layer == 0, "still {still}, layer {layer}");
    }
}

/// In the second ring, whose patches soften a glow nearer than 0.5 m.
#[test]
fn gpu_a_patch_on_a_glowing_thing_itself_does_not_aim_into_it() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut scene = dark();
    let ground = (Vec3::new(0.0, -0.1, -20.0), Vec3::new(8.0, 0.2, 8.0));
    ssil::block(&mut scene, "ground", ground, [0.5; 3]);
    // 0.4 m from its middle to a corner.
    let sign = (Vec3::new(0.0, 1.0, -20.0), Vec3::splat(0.46));
    ssil::block(&mut scene, "sign", sign, BLACK);
    scene.materials.get_mut("sign").unwrap().emissive = [4.0; 3];
    let mut eye = Camera::new(Vec3::new(0.0, 3.0, 0.0), -90.0, -7.0);
    eye.fov = 14.0;
    let base = scene.find_entity_by_name("Camera").unwrap();
    scene.world.camera_mut(base).unwrap().fov = eye.fov;
    let mut view = ssil::view(&r);
    frames(&mut r, &mut view, &scene, &eye, SETTLED);
    let held = patches(&r, &view);
    let ring = |p: &Patch| p.side / 6 == 1;
    let [on, into] = aiming(&held, |p| ring(p) && p.at().y > 0.5);
    let [about, aim] = aiming(&held, |p| ring(p) && p.at().y < 0.1);
    eprintln!("[surface cache] on the sign {into} of {on} aim, about it {aim} of {about}");
    assert!(
        on > 0 && into == 0,
        "{into} of {on} aim into their own sign"
    );
    assert!(aim * 2 > about && about > 4, "{aim} of {about} about it");
}
