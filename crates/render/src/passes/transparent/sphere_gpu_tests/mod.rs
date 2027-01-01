//! The `Sphere` refraction model: what a glass ball shows of a wall and of the sky.

mod beyond;
mod traced;

use glam::Vec3;

use super::custom_gpu_tests::slab;
use crate::{readback, RenderView, Renderer, OFFSCREEN_FORMAT};
use rusty_components::{MaterialAsset, MaterialComponent, RefractionModel, RenderMode};
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::{Camera, Scene};

const RES: u32 = 64;
const EYE: f32 = 5.0;

fn glow(emissive: [f32; 3]) -> MaterialAsset {
    MaterialAsset {
        base_color: [0.0; 3],
        emissive,
        ..MaterialAsset::default()
    }
}

fn glass(refraction_model: RefractionModel) -> MaterialAsset {
    MaterialAsset {
        render_mode: RenderMode::Transparent,
        alpha: 0.0,
        preserve_specular: false,
        refraction_model,
        thickness: 2.0,
        ..MaterialAsset::default()
    }
}

/// A ball two metres across before a wall red above the eye and blue below, under a green sky.
fn ball(look: MaterialAsset, wall: f32) -> Scene {
    let mut scene = Scene::new();
    scene.flat_ambient();
    let sky = rusty_test_support::temp::dir().join("sphere_green_sky.png");
    image::RgbaImage::from_pixel(2, 1, image::Rgba([0, 255, 0, 255]))
        .save(&sky)
        .unwrap();
    scene.skybox_path = sky.to_string_lossy().into_owned();
    let size = Vec3::new(40.0, 20.0, 0.1);
    for (name, y, emissive) in [
        ("Above", 10.0, [1.0, 0.0, 0.0]),
        ("Below", -10.0, [0.0, 0.0, 1.0]),
    ] {
        slab(
            &mut scene,
            name,
            (Vec3::new(0.0, y, wall), size),
            glow(emissive),
        );
    }
    let id = create_entity(&mut scene, "Ball", Some(Primitive::Sphere));
    scene.world.transform_mut(id).unwrap().scale = Vec3::splat(2.0);
    let worn = MaterialComponent::new("ball".to_owned());
    scene.world.set_material(id, Some(worn));
    scene.materials.insert("ball".into(), look);
    scene
}

fn shot(r: &mut Renderer, scene: &Scene) -> Vec<u8> {
    shot_from(r, scene, &camera())
}

fn shot_from(r: &mut Renderer, scene: &Scene, eye: &Camera) -> Vec<u8> {
    let mut view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, RES, RES);
    let out = view.color_target_view().unwrap();
    r.render(&mut view, scene, eye, &out, false);
    let target = view.color_target().unwrap();
    readback::read_texture_rgba8(&r.device, &r.queue, target, RES, RES)
}

fn camera() -> Camera {
    Camera::new(Vec3::new(0.0, 0.0, EYE), -90.0, 0.0)
}

/// Where the ball's own surface shows `across` and `up` of its radius from its middle.
fn at(px: &[u8], across: f32, up: f32) -> [i32; 3] {
    let side = (px.len() / 4).isqrt() as u32;
    let p = Vec3::new(across, up, (1.0 - across * across - up * up).sqrt());
    let clip = camera().build_view_projection(1.0) * p.extend(1.0);
    let texel = |ndc: f32| ((ndc * 0.5 + 0.5) * side as f32) as u32;
    let (x, y) = (texel(clip.x / clip.w), texel(-clip.y / clip.w));
    let i = ((y * side + x) * 4) as usize;
    [0, 1, 2].map(|c| i32::from(px[i + c]))
}

#[test]
fn gpu_a_glass_ball_turns_what_is_behind_it_upside_down() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let px = shot(&mut r, &ball(glass(RefractionModel::Planar), -6.0));
    let [high, low] = [0.4, -0.4].map(|up| at(&px, 0.0, up));
    assert!(
        high[0] > 100 && high[2] < 20,
        "a slab keeps it up: {high:?}"
    );
    assert!(low[2] > 100 && low[0] < 20, "a slab keeps it down: {low:?}");
    let px = shot(&mut r, &ball(glass(RefractionModel::Sphere), -6.0));
    let [high, low] = [0.4, -0.4].map(|up| at(&px, 0.0, up));
    assert!(high[2] > 100 && high[0] < 20, "blue on top: {high:?}");
    assert!(low[0] > 100 && low[2] < 20, "red below: {low:?}");
}

#[test]
fn gpu_a_ray_bent_off_the_screen_reads_the_sky_and_not_the_edge() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let px = shot(&mut r, &ball(glass(RefractionModel::Sphere), -6.0));
    for side in [0.85, -0.85] {
        let [red, green, blue] = at(&px, side, 0.0);
        assert!(
            green > red + 100 && green > blue + 100,
            "the sky at the rim: {red} {green} {blue}"
        );
    }
}

#[test]
fn gpu_a_ball_absorbs_over_the_way_through_it_and_not_the_way_behind() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let mut lit = |thickness: f32, wall: f32| {
        let look = MaterialAsset {
            transmittance_color: [0.5; 3],
            thickness,
            ..glass(RefractionModel::Sphere)
        };
        at(&shot(&mut r, &ball(look, wall)), 0.0, 0.4)[2]
    };
    let (thin, thick, far) = (lit(0.5, -6.0), lit(2.0, -6.0), lit(2.0, -12.0));
    assert!(thin > thick + 30, "more glass, less light: {thin} {thick}");
    assert!((far - thick).abs() <= 2, "a further wall: {far} {thick}");
}
