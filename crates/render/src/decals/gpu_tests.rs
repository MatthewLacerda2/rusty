use glam::Vec3;

use super::gpu_fixture::{centre, grey, lamp, red, stage, stamp};
use crate::test_gpu::headless_or_skip;
use rusty_components::{DecalBlend, MaterialAsset};
use rusty_scene::decal::DecalSpec;

#[test]
fn gpu_a_decal_is_dark_unlit_and_coloured_under_a_lamp() {
    let Some(mut renderer) = headless_or_skip(96, 96) else {
        return;
    };
    let marked = |lit: bool| {
        let mut scene = stage(grey(0.8), 0.0);
        stamp(&mut scene, Vec3::Y, red());
        if lit {
            lamp(&mut scene, 2.0);
        }
        scene
    };
    let (unlit, counters) = centre(&mut renderer, &marked(false), false);
    assert_eq!(counters.decals_visible, 1, "{counters:?}");
    assert!(
        unlit.iter().sum::<i32>() < 30,
        "an unlit decal glows: {unlit:?}"
    );
    let (shown, _) = centre(&mut renderer, &marked(true), false);
    assert!(
        shown[0] > 80,
        "the lamp does not light the decal: {shown:?}"
    );
    assert!(shown[0] > shown[1] + 50, "the decal is not red: {shown:?}");
}

#[test]
fn gpu_a_wet_decal_catches_the_lamps_highlight() {
    let Some(mut renderer) = headless_or_skip(96, 96) else {
        return;
    };
    let wet = MaterialAsset {
        roughness: 0.08,
        decal: DecalBlend {
            albedo: 0.0,
            normal: 0.0,
            metallic: 0.0,
            ..DecalBlend::default()
        },
        ..MaterialAsset::default()
    };
    let floor = |stamped: bool| {
        let mut scene = stage(grey(0.1), 0.0);
        lamp(&mut scene, 3.0);
        scene.materials.insert("wet".into(), wet.clone());
        if stamped {
            let material = Some("wet".into());
            let spec = DecalSpec {
                material,
                ..DecalSpec::default()
            };
            stamp(&mut scene, Vec3::Y, spec);
        }
        scene
    };
    let (matte, _) = centre(&mut renderer, &floor(false), false);
    let (shiny, _) = centre(&mut renderer, &floor(true), false);
    let sum = |p: [i32; 3]| p.iter().sum::<i32>();
    assert!(
        sum(shiny) > sum(matte) + 60,
        "no highlight on the wet patch: {shiny:?} vs dry {matte:?}"
    );
}

#[test]
fn gpu_a_decals_normal_map_is_read_at_its_materials_scale() {
    let Some(mut renderer) = headless_or_skip(96, 96) else {
        return;
    };
    let path = rusty_test_support::temp::dir().join("rusty_3349_decal_n.png");
    let lean = image::RgbaImage::from_pixel(4, 4, image::Rgba([218, 128, 218, 255]));
    lean.save(&path).unwrap();
    let mut drawn = |map: bool, normal_scale: f32| {
        let mut scene = stage(grey(0.5), 0.0);
        lamp(&mut scene, 3.0);
        let stamped = MaterialAsset {
            normal_map: map.then(|| path.to_string_lossy().into_owned().into()),
            normal_scale,
            ..grey(0.5)
        };
        scene.materials.insert("dent".into(), stamped);
        let spec = DecalSpec {
            material: Some("dent".into()),
            ..DecalSpec::default()
        };
        stamp(&mut scene, Vec3::Y, spec);
        centre(&mut renderer, &scene, false).0
    };
    let (none, zero, one) = (drawn(false, 1.0), drawn(true, 0.0), drawn(true, 1.0));
    let apart = |a: [i32; 3], b: [i32; 3]| (a[0] - b[0]).abs();
    assert!(apart(one, none) > 6, "the control: {one:?} vs {none:?}");
    assert!(apart(zero, none) <= 1, "0 leaves it: {zero:?} vs {none:?}");
}
