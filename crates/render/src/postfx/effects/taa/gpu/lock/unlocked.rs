use glam::Vec3;

use super::super::fixture::renderer;
use super::line::{furthest, lined, steps, view_at, FREE, GLOW};
use crate::postfx::effects::taa::params::Rules;
use crate::Renderer;
use rusty_components::{MaterialAsset, MaterialComponent, RenderMode, TaaQuality, TaaReactive};
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::Scene;

/// What the locks change in a settled view.
fn locks_change(r: &mut Renderer, s: &Scene) -> f32 {
    let (mut a, mut b) = (view_at(r, 1.0), view_at(r, 1.0));
    let on = steps(r, &mut a, (s, Rules::default()), 24);
    let off = steps(r, &mut b, (s, FREE), 24);
    furthest(&on, &off)
}

fn behind_glass(mut s: Scene, reactive: TaaReactive) -> Scene {
    let id = create_entity(&mut s, "Glass", Some(Primitive::Box));
    let mut t = s.world.transform_mut(id).unwrap();
    (t.position, t.scale) = (Vec3::new(0.0, 0.0, -3.0), Vec3::new(20.0, 20.0, 0.02));
    drop(t);
    let glass = MaterialAsset {
        render_mode: RenderMode::Transparent,
        alpha: 0.2,
        reactive,
        ..MaterialAsset::default()
    };
    s.materials.insert("Glass".into(), glass);
    let glass = MaterialComponent::new("Glass".to_string());
    s.world.set_material(id, Some(glass));
    s
}

fn at_quality(quality: TaaQuality) -> Scene {
    let mut s = lined(1.0);
    let cam = s.find_entity_by_name("Camera").unwrap();
    s.world.camera_mut(cam).unwrap().taa_quality = quality;
    s
}

#[test]
fn gpu_a_reactive_pixel_is_never_locked() {
    let Some(mut r) = renderer() else { return };
    let glazed = |reactive| behind_glass(lined(1.0), reactive);
    let open = locks_change(&mut r, &lined(1.0));
    let still = locks_change(&mut r, &glazed(TaaReactive::Auto));
    let full = locks_change(&mut r, &glazed(TaaReactive::Full));
    assert!(open > 0.1 * GLOW, "in the open, the line locks: {open:.2}");
    assert!(still > 0.0, "behind a still pane it does too: {still:.2}");
    assert_eq!(full, 0.0, "behind a reactive translucent it does not");
}

#[test]
fn gpu_the_locks_run_from_quality_medium_up() {
    let Some(mut r) = renderer() else { return };
    for quality in TaaQuality::ALL {
        let change = locks_change(&mut r, &at_quality(quality));
        let cheap = matches!(quality, TaaQuality::VeryLow | TaaQuality::Low);
        assert_eq!(change == 0.0, cheap, "{quality:?}: {change:.2}");
    }
}
