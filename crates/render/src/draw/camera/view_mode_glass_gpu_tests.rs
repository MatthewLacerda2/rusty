//! A debug view on a transparent surface lays its value down as its blend does in `"Shaded"`.

use super::view_mode_gpu_fixture::{near, shot, srgb, wall, ALBEDO, RES};
use glam::Vec3;
use rusty_components::{MaterialAsset, MaterialComponent, RenderMode};
use rusty_scene::create::{create_entity, Primitive};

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

/// Preserve specular blends premultiplied (`One, OneMinusSrcAlpha`), plain Alpha straight: both
/// show the pane's albedo over the wall's at the pane's opacity.
#[test]
fn gpu_a_glass_value_blends_over_the_wall_at_its_opacity() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let want = srgb([0, 1, 2].map(|k| ALPHA * GLASS[k] + (1.0 - ALPHA) * ALBEDO[k]));
    for preserve_specular in [true, false] {
        let (mut scene, cam) = wall();
        let id = create_entity(&mut scene, "Pane", Some(Primitive::Box));
        {
            let mut t = scene.world.transform_mut(id).unwrap();
            (t.position, t.scale) = (Vec3::new(0.0, 0.0, -2.0), Vec3::new(4.0, 4.0, 0.05));
        }
        scene
            .materials
            .insert("Pane".into(), pane(preserve_specular));
        let material = Some(MaterialComponent::new("Pane"));
        scene.world.set_material(id, material);
        let got = shot(&mut r, &mut scene, Some(cam), "Albedo");
        near(got, want, &format!("preserve_specular {preserve_specular}"));
    }
}
