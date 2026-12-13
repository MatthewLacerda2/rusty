//! A debug view on a transparent surface lays its value down as its blend does in `"Shaded"`.

use super::gpu_fixture::{near, shot, srgb, wall, ALBEDO, RES};
use glam::Vec3;
use rusty_components::{LightComponent, MaterialAsset, MaterialComponent, RenderMode};
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::Scene;

const GLASS: [f32; 3] = [0.2, 0.2, 0.8];
const ALPHA: f32 = 0.3;

fn pane(preserve_specular: bool) -> MaterialAsset {
    MaterialAsset {
        base_color: GLASS,
        render_mode: RenderMode::Transparent,
        alpha: ALPHA,
        preserve_specular,
        ..MaterialAsset::default()
    }
}

/// The wall with `asset` as a pane before it, the lamp between it and the camera.
fn glass(asset: MaterialAsset) -> (Scene, u32) {
    let (mut scene, cam) = wall();
    let id = create_entity(&mut scene, "Pane", Some(Primitive::Box));
    {
        let mut t = scene.world.transform_mut(id).unwrap();
        (t.position, t.scale) = (Vec3::new(0.0, 0.0, -2.0), Vec3::new(4.0, 4.0, 0.05));
    }
    scene.materials.insert("Pane".into(), asset);
    scene
        .world
        .set_material(id, Some(MaterialComponent::new("Pane")));
    (scene, cam)
}

/// Preserve specular blends premultiplied (`One, OneMinusSrcAlpha`), plain Alpha straight: both
/// show the pane's albedo over the wall's at the pane's opacity.
#[test]
fn gpu_a_glass_value_blends_over_the_wall_at_its_opacity() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let want = srgb([0, 1, 2].map(|k| ALPHA * GLASS[k] + (1.0 - ALPHA) * ALBEDO[k]));
    for preserve_specular in [true, false] {
        let (mut scene, cam) = glass(pane(preserve_specular));
        let got = shot(&mut r, &mut scene, Some(cam), "Albedo");
        near(got, want, &format!("preserve_specular {preserve_specular}"));
    }
}

/// Preserve specular's lit diffuse already took alpha, so the blend must not again: with no
/// specular (F0 and F90 of 0) it lays down what plain Alpha does.
#[test]
fn gpu_a_preserve_specular_lighting_value_takes_alpha_once() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let matte = |preserve_specular| MaterialAsset {
        specular: 0.0,
        ..pane(preserve_specular)
    };
    // Dim, so the lit pane never clips.
    let dim = |asset| {
        let (mut scene, cam) = glass(asset);
        let lamp = scene.find_entity_by_name("Lamp").unwrap();
        let light = scene.world.light(lamp).map(|l| l.clone());
        let light = light.map(|l| LightComponent {
            intensity: 0.05,
            ..l
        });
        scene.world.set_light(lamp, light);
        (scene, cam)
    };
    for mode in ["DirectOnly", "IndirectOnly", "LightingOnly"] {
        let (mut plain, cam) = dim(matte(false));
        let want = shot(&mut r, &mut plain, Some(cam), mode);
        assert!(want.iter().all(|&c| c < 250), "{mode}: {want:?} clips");
        let (mut preserved, cam) = dim(matte(true));
        let got = shot(&mut r, &mut preserved, Some(cam), mode);
        near(got, want, mode);
    }
}
