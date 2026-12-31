//! `MaterialAsset::normal_scale` as drawn (`forward::maps::scale_normal`): each case is held
//! against the frame of a map that stores the scaled slope itself.

use std::path::Path;

use glam::Vec3;
use image::{Rgba, RgbaImage};

use crate::{readback, RenderView, Renderer, OFFSCREEN_FORMAT};
use rusty_asset::sidecar::{set_texture, Compression, TextureSettings, TextureType};
use rusty_components::{DetailLayer, MaterialAsset, MaterialComponent, Tonemap, UvMapping};
use rusty_scene::create::defaults::default_post_processing;
use rusty_scene::create::{create_live_light, Primitive};
use rusty_scene::{Camera, Scene};

const SIDE: u32 = 32;
// x and y of 0.5: scale 2 makes the slope `DOUBLED` stores, 0 the one `FLAT` stores.
const TILT: [u8; 3] = [191, 191, 218];
const DOUBLED: [u8; 3] = [208, 208, 184];
const FLAT: [u8; 3] = [128, 128, 255];

fn map(name: &str, texel: [u8; 3]) -> String {
    let [x, y, z] = texel;
    saved(name, RgbaImage::from_pixel(4, 4, Rgba([x, y, z, 255])))
}

fn temp_png(name: &str) -> String {
    let path = rusty_test_support::temp::dir().join(format!("rusty_{name}.png"));
    path.to_string_lossy().into_owned()
}

/// `image` as an uncompressed normal map.
fn saved(name: &str, image: RgbaImage) -> String {
    let path = temp_png(name);
    image.save(&path).unwrap();
    let settings = TextureSettings {
        texture_type: TextureType::NormalMap,
        compression: Compression::None,
        ..Default::default()
    };
    set_texture(Path::new(&path), settings).unwrap();
    path
}

// A matte floor under a low sun, seen from above.
fn frame(renderer: &mut Renderer, asset: MaterialAsset) -> Vec<u8> {
    let mut scene = Scene::new();
    crate::test_gpu::black_sky(&mut scene);
    scene.ambient_intensity = 0.0;
    let id = rusty_scene::create::create_entity(&mut scene, "Floor", Some(Primitive::Plane));
    scene.world.transform_mut(id).unwrap().scale = Vec3::splat(8.0);
    let worn = MaterialComponent::new("m".to_string());
    scene.world.set_material(id, Some(worn));
    scene.materials.insert("m".to_string(), asset);
    let sun = create_live_light(&mut scene, "Sun", Primitive::DirectionalLight);
    let turned = glam::Quat::from_euler(glam::EulerRot::YXZ, 0.7, -0.4, 0.0);
    scene.world.transform_mut(sun).unwrap().rotation = turned;
    let mut vc = default_post_processing();
    (vc.active, vc.bloom.active, vc.ssr.active) = (true, false, false);
    vc.tonemapping.mode = Tonemap::None;
    scene.world.set_post_processing(id, Some(vc));
    let mut view = RenderView::offscreen(&renderer.device, OFFSCREEN_FORMAT, SIDE, SIDE);
    let out = view.color_target_view().unwrap();
    let camera = Camera::new(Vec3::new(0.0, 6.0, 0.0), -90.0, -89.0);
    renderer.render(&mut view, &scene, &camera, &out, false);
    let texture = view.color_target().unwrap();
    readback::read_texture_rgba8(&renderer.device, &renderer.queue, texture, SIDE, SIDE)
}

fn matte(normal_map: Option<&str>, normal_scale: f32, uv_mapping: UvMapping) -> MaterialAsset {
    MaterialAsset {
        base_color: [0.5; 3],
        roughness: 1.0,
        normal_map: normal_map.map(Into::into),
        normal_scale,
        uv_mapping,
        ..MaterialAsset::default()
    }
}

/// The largest difference of any channel of any pixel.
fn off(a: &[u8], b: &[u8]) -> u8 {
    a.iter().zip(b).map(|(x, y)| x.abs_diff(*y)).max().unwrap()
}

#[test]
fn gpu_the_normal_scale_multiplies_the_slope_under_every_mapping_and_under_a_detail_map() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(SIDE, SIDE) else {
        return;
    };
    let tilt = map("tilt_3349", TILT);
    let doubled = map("doubled_3349", DOUBLED);
    let flat = map("flat_3349", FLAT);
    // Detail: albedo and smoothness neutral, the normal leaning (G normal y, A normal x).
    let detail = temp_png("detail_3349");
    let lean = RgbaImage::from_pixel(4, 4, Rgba([128, 104, 128, 152]));
    lean.save(&detail).unwrap();
    let mappings = [UvMapping::Uv0, UvMapping::Planar, UvMapping::Triplanar];
    for (mapping, layered) in mappings.into_iter().flat_map(|m| [(m, false), (m, true)]) {
        let mut draw = |map: Option<&str>, scale: f32| {
            let mut asset = matte(map, scale, mapping);
            asset.detail = layered.then(|| DetailLayer {
                map: Some(detail.as_str().into()),
                ..DetailLayer::default()
            });
            frame(&mut r, asset)
        };
        let case = format!("{mapping:?}, detail {layered}");
        let none = draw(None, 1.0);
        let (zero, one, two) = (
            draw(Some(&tilt), 0.0),
            draw(Some(&tilt), 1.0),
            draw(Some(&tilt), 2.0),
        );
        let (as_flat, as_doubled) = (draw(Some(&flat), 1.0), draw(Some(&doubled), 1.0));
        assert!(off(&zero, &none) <= 1, "{case}: 0 draws as no map");
        assert!(off(&zero, &as_flat) <= 2, "{case}: and as a flat one");
        assert!(off(&two, &as_doubled) <= 2, "{case}: 2 leans twice as far");
        assert!(off(&one, &none) > 6, "{case}: the control: the tilt shows");
        assert!(off(&two, &one) > 6, "{case}: 2 leans further than 1");
    }
}

#[test]
fn gpu_a_flattened_busy_normal_map_widens_no_highlight() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(SIDE, SIDE) else {
        return;
    };
    let busy = RgbaImage::from_fn(64, 64, |x, y| {
        Rgba([[218, 37][(x + y) as usize % 2], 128, 218, 255])
    });
    let path = saved("busy_3349", busy);
    let glossy = |map: Option<&str>, scale: f32| MaterialAsset {
        base_color: [0.5; 3],
        metallic: 1.0,
        roughness: 0.3,
        normal_map: map.map(Into::into),
        normal_scale: scale,
        tiling: [16.0; 2],
        ..MaterialAsset::default()
    };
    let none = frame(&mut r, glossy(None, 1.0));
    let one = frame(&mut r, glossy(Some(&path), 1.0));
    let zero = frame(&mut r, glossy(Some(&path), 0.0));
    assert!(off(&one, &none) > 6, "the control: the spread shows");
    assert!(
        off(&zero, &none) <= 1,
        "0 takes the widening with the slope"
    );
}
