//! A tree's leaves are cut out, which no ray hits: its ray mesh blocks and bounces the light.

use super::*;
use rusty_components::{RenderMode, ShadowCasting};
use rusty_scene::create::create_entity;

/// A crown of leaves alone, its ray mesh a ball of its size.
fn crown(scene: &mut Scene, at: Vec3, size: f32, rays: bool) {
    let id = create_entity(scene, "Crown", Some(Primitive::Sphere));
    let mut t = scene.world.transform_mut(id).unwrap();
    (t.position, t.scale) = (at, Vec3::splat(size));
    drop(t);
    let leaves = rusty_components::MaterialAsset {
        render_mode: RenderMode::Cutout,
        ..Default::default()
    };
    scene.materials.insert("leaves".into(), leaves);
    let worn = rusty_components::MaterialComponent::new("leaves".to_string());
    scene.world.set_material(id, Some(worn));
    scene.world.set_static(id, true);
    let mut mesh = scene.world.mesh_mut(id).unwrap();
    mesh.cast_shadows = ShadowCasting::Off;
    mesh.ray_mesh = rays.then(|| "Sphere".to_string());
    mesh.ray_mesh_color = [0.9, 0.02, 0.02];
}

fn settled(scene: &Scene, cam: &Camera) -> Option<Vec<Patch>> {
    let mut r = renderer()?;
    let mut view = ssil::view(&r);
    frames(&mut r, &mut view, scene, cam, SETTLED);
    Some(patches(&r, &view))
}

/// A white wall, a crown before it and the sun behind it, which the wall's face never sees.
#[test]
fn gpu_a_red_crown_tints_the_white_wall_beside_it() {
    let lit = |rays: bool| {
        let mut scene = floor();
        scene.ambient_color = Vec3::ZERO;
        let wall = (Vec3::new(0.0, 1.5, -6.0), Vec3::new(6.0, 3.0, 0.2));
        ssil::block(&mut scene, "wall", wall, [0.9; 3]);
        crown(&mut scene, Vec3::new(0.0, 1.8, -3.9), 2.0, rays);
        sun(&mut scene, Vec3::new(0.0, -1.0, 0.7));
        let cam = Camera::new(Vec3::new(4.0, 1.5, -1.5), -132.0, 0.0);
        let mut face = settled(&scene, &cam)?;
        face.retain(|p| p.faces(Vec3::Z) && p.at().x.abs() < 1.5 && p.at().y > 0.5);
        let sum: Vec3 = face.iter().map(Patch::irradiance).sum();
        eprintln!("[trees] rays {rays}: {} patches, {sum}", face.len());
        assert!(face.len() > 8, "the wall is seen");
        Some(sum)
    };
    let (Some(bare), Some(red)) = (lit(false), lit(true)) else {
        return;
    };
    // The sun is a warm white.
    let tint = (red.x / red.y) / (bare.x / bare.y);
    assert!(tint > 1.3, "{red} beside the crown, {bare} without");
}

/// Crowns over one half of the floor, under the ambient alone.
#[test]
fn gpu_the_ground_under_a_wood_is_darker_than_open_ground_and_not_black() {
    let lit = |rays: bool| {
        let mut scene = floor();
        scene.ambient_color = Vec3::splat(0.5);
        for (x, z) in (0..4).flat_map(|x| (0..4).map(move |z| (x as f32, z as f32))) {
            let at = Vec3::new(1.5 + x * 2.2, 2.6, -12.0 + z * 2.2);
            crown(&mut scene, at, 2.0, rays);
        }
        let cam = Camera::new(Vec3::new(0.0, 1.4, 3.0), -90.0, -8.0);
        let ground = settled(&scene, &cam)?;
        let between = |x: [f32; 2]| {
            let (lo, hi) = (Vec3::new(x[0], -0.1, -11.0), Vec3::new(x[1], 0.1, -6.5));
            let (light, count) = mean(&ground, (lo, hi));
            assert!(count > 8, "{count} patches seen");
            light.y
        };
        Some((between([2.0, 5.0]), between([-6.0, -3.0])))
    };
    let (Some(bare), Some((under, open))) = (lit(false), lit(true)) else {
        return;
    };
    eprintln!("[trees] bare {bare:?}, under {under}, open {open}");
    assert!((bare.0 - bare.1).abs() < 0.02 * bare.1, "leaves alone");
    assert!(under < 0.7 * open, "{under} under the wood, {open} beside");
    assert!(under > 0.05 * open, "{under} is not black");
}
