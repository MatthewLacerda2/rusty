use std::time::Duration;

use super::SLICE;
use crate::readback::read_mip_bytes;
use crate::Renderer;
use rusty_asset::MapRef;
use rusty_test_support::temp;

/// Asked every frame until it answers: how many frames it took, and the answer.
fn load(r: &mut Renderer, path: &str) -> (u32, bool) {
    for frame in 1..5000 {
        if let Some(read) = r.load_sky_ahead(path) {
            return (frame, read);
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("never read");
}

fn save(name: &str, image: image::DynamicImage) -> String {
    let path = temp::dir().join(name);
    image.save(&path).expect("write the sky");
    path.to_string_lossy().into_owned()
}

fn levels(r: &mut Renderer, path: &str) -> Vec<Vec<u8>> {
    let tex = r.load_texture(&MapRef::from(path));
    let (w, h) = (tex.texture.width(), tex.texture.height());
    let texel = tex.texture.format().block_copy_size(None).unwrap();
    let all = 0..tex.texture.mip_level_count();
    let read = |l: u32| {
        let size = ((w >> l).max(1), (h >> l).max(1));
        read_mip_bytes(&r.device, &r.queue, (&tex.texture, l, 0), size, texel)
    };
    all.map(read).collect()
}

/// More than one slice as half floats, and not a whole number of them.
const SIZE: (u32, u32) = (1024, 777);

#[test]
fn gpu_a_sky_read_ahead_is_the_one_the_frame_would_load() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(8, 8) else {
        return;
    };
    let (w, h) = SIZE;
    assert!((w * h * 8) as usize > SLICE);
    let hdr = image::Rgb32FImage::from_fn(w, h, |x, y| {
        image::Rgb([x as f32 / 9.0, y as f32 / 7.0, 0.5])
    });
    let ldr = image::RgbaImage::from_fn(w, h, |x, y| {
        image::Rgba([x as u8, y as u8, (x ^ y) as u8, 255])
    });
    let skies = [save("ahead.hdr", hdr.into()), save("ahead.png", ldr.into())];
    for path in skies {
        let (frames, read) = load(&mut r, &path);
        assert!(read, "{path}");
        assert!(r.gpu_textures.contains_key(path.as_str()));
        eprintln!("[ahead] {path}: {frames} frames");
        let ahead = levels(&mut r, &path);
        r.gpu_textures.remove(path.as_str());
        assert!(ahead.len() > 1);
        assert!(ahead == levels(&mut r, &path), "{path}");
    }
}

#[test]
fn gpu_a_file_that_is_no_image_or_missing_answers_no() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(8, 8) else {
        return;
    };
    let cut = temp::dir().join("cut.hdr");
    std::fs::write(
        &cut,
        b"#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y 64 +X 128\n\x02",
    )
    .unwrap();
    for path in [cut.to_string_lossy().into_owned(), "no/such.hdr".into()] {
        assert!(!load(&mut r, &path).1, "{path}");
        assert!(!r.gpu_textures.contains_key(path.as_str()));
    }
    assert_eq!(r.load_sky_ahead(""), Some(true), "the procedural sky");
}
