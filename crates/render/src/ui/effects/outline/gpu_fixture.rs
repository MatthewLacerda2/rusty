use glam::{Vec2, Vec4};

use crate::ui::effects::gpu_fixture::{canvas, element, Frames, SIZE};
use rusty_components::{ImageComponent, ShapeGlow};
use rusty_scene::Scene;

/// An opaque white disc filling a clear square.
pub(super) fn disc(name: &str) -> String {
    let path = rusty_test_support::temp::dir().join(name);
    let image = image::RgbaImage::from_fn(64, 64, |x, y| {
        let from = Vec2::new(x as f32 - 31.5, y as f32 - 31.5).length();
        image::Rgba([255, 255, 255, if from < 32.0 { 255 } else { 0 }])
    });
    image.save(&path).expect("write the disc");
    path.to_string_lossy().into_owned()
}

pub(super) fn green(size: f32) -> ShapeGlow {
    ShapeGlow {
        size,
        color: Vec4::new(0.0, 1.0, 0.0, 1.0),
        ..Default::default()
    }
}

const RECT: [f32; 4] = [16.0, 16.0, 32.0, 32.0];

pub(super) fn picture(edit: impl Fn(&mut Scene, u32, &mut ImageComponent)) -> Option<Vec<u8>> {
    let mut renderer = crate::test_gpu::headless_or_skip(SIZE, SIZE)?;
    let (mut scene, root) = canvas();
    let back = element(&mut scene, root, [0.0, 0.0, 64.0, 64.0]);
    scene.world.image_mut(back).expect("image").color = Vec4::new(0.0, 0.0, 0.0, 1.0);
    let id = element(&mut scene, root, RECT);
    let mut image = ImageComponent {
        texture: Some(disc("disc.png").into()),
        color: Vec4::new(1.0, 0.0, 0.0, 1.0),
        ..Default::default()
    };
    edit(&mut scene, id, &mut image);
    scene.world.set_image(id, Some(image));
    Some(Frames::new(&renderer).frame(&mut renderer, &scene).1)
}

/// Red and green at a point, y up.
pub(super) fn at(img: &[u8], x: usize, y: usize) -> (u8, u8) {
    let i = ((SIZE as usize - 1 - y) * SIZE as usize + x) * 4;
    (img[i], img[i + 1])
}
