//! A texture streamed down and grown back, over and over, leaves nothing freed in the heap.

use glam::Vec3;
use rusty_asset::MapRef;
use rusty_components::{MaterialAsset, MaterialComponent};
use rusty_render::{RenderView, Renderer, OFFSCREEN_FORMAT};
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::{Camera, Scene};

use super::heap;

/// A side each read decodes whole: 16 MiB, far past glibc's first mmap threshold.
const SIDE: u32 = 2048;
const MAPS: usize = 3;
/// Freed bytes the heap may gain over the cycles. Measured on lavapipe: 0 MiB with the
/// threshold pinned, 48 MiB without.
const SLACK: u64 = 8 << 20;

fn noise(name: &str, seed: u32) -> MapRef {
    let path = rusty_test_support::temp::dir().join(format!("{name}.png"));
    let mut x = seed.wrapping_mul(2_654_435_761) | 1;
    let image = image::RgbaImage::from_fn(SIDE, SIDE, |_, _| {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        let [r, g, b, _] = x.to_le_bytes();
        image::Rgba([r, g, b, 255])
    });
    image.save(&path).expect("a test image");
    MapRef::new(path.to_string_lossy().into_owned())
}

/// One box per map, `z` metres in front of the camera.
fn boxes(maps: &[MapRef], z: f32) -> Scene {
    let mut scene = Scene::new();
    scene.skybox_path = String::new();
    for (i, map) in maps.iter().enumerate() {
        let id = create_entity(&mut scene, &format!("Box_{i}"), Some(Primitive::Box));
        let x = (i as f32 - (maps.len() as f32 - 1.0) * 0.5) * 1.05;
        scene.world.transform_mut(id).expect("made").position = Vec3::new(x, 0.0, -z);
        let material = MaterialAsset {
            base_color_map: Some(map.clone()),
            ..MaterialAsset::default()
        };
        scene.materials.insert(format!("m{i}"), material);
        scene
            .world
            .set_material(id, Some(MaterialComponent::new(format!("m{i}"))));
    }
    scene
}

fn frames(r: &mut Renderer, scene: &Scene, n: u32) {
    let mut view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, 64, 64);
    let eye = Camera::new(Vec3::ZERO, -90.0, 0.0);
    for _ in 0..n {
        let out = view.color_target_view().expect("offscreen");
        r.render(&mut view, scene, &eye, &out, false);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

/// Draws `far` with no budget: every level is let go.
fn starve(r: &mut Renderer, far: &Scene) {
    let budget = std::mem::take(&mut r.quality.texture_streaming.budget_mb);
    frames(r, far, 40);
    r.quality.texture_streaming.budget_mb = budget;
}

fn freed() -> u64 {
    let h = heap().expect("glibc");
    h.held.saturating_sub(h.in_use)
}

#[test]
fn gpu_streaming_reads_keep_nothing_freed_in_the_heap() {
    rusty_test_support::alone!(|| {
        if heap().is_none() {
            return;
        }
        let Some(mut r) = rusty_render::test_gpu::headless_or_skip(64, 64) else {
            return;
        };
        r.stream_textures(true);
        let maps: Vec<_> = (0..MAPS)
            .map(|i| noise(&format!("streamed_heap_{i}"), i as u32 + 1))
            .collect();
        let (near, far) = (boxes(&maps, 1.5), boxes(&maps, 200.0));
        starve(&mut r, &far);
        let before = freed();
        for _ in 0..6 {
            frames(&mut r, &near, 40);
            starve(&mut r, &far);
        }
        let (after, reads) = (freed(), r.stream_counts().reads);
        println!(
            "{reads} streaming reads: the heap held {} MiB freed before, {} MiB after",
            before >> 20,
            after >> 20
        );
        assert!(
            reads >= 6,
            "only {reads} reads: the cycles never grew a texture back"
        );
        assert!(
            after <= before + SLACK,
            "{reads} streaming reads left the heap holding {} MiB freed, {} MiB before: \
             freed decodes stay resident (`rusty_render::return_large_frees` not in force)",
            after >> 20,
            before >> 20
        );
    });
}
