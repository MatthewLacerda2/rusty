use super::{full_chain_len, MipGenerator, TextureKind};
use crate::ops::Staging;
use crate::readback;
use crate::shaders::ShaderRegistry;
use crate::test_gpu::{device_or_skip, Gpu};

struct Fixture {
    mips: MipGenerator,
    staging: Staging,
    gpu: Gpu,
}

impl Fixture {
    fn or_skip() -> Option<Self> {
        let gpu = device_or_skip()?;
        let mut registry = ShaderRegistry::new(rusty_shadergen::engine_shader_dir());
        Some(Self {
            mips: MipGenerator::new(&gpu.device, &mut registry),
            staging: Staging::new(&gpu.device),
            gpu,
        })
    }

    fn level_one(&self, kind: TextureKind, image: &image::RgbaImage) -> Vec<u8> {
        let (device, queue) = (&self.gpu.device, &self.gpu.queue);
        let (w, h) = image.dimensions();
        let chain = (full_chain_len(w, h), true);
        let writes = (queue, &self.staging);
        let texture = crate::textures::upload((device, writes), "mip", image, chain);
        self.mips.generate(device, queue, &texture, kind);
        let below = ((w / 2).max(1), (h / 2).max(1));
        readback::read_mip_rgba8(device, queue, (&texture, 1, 0), below)
    }
}

fn row(values: &[u8]) -> image::RgbaImage {
    image::RgbaImage::from_fn(values.len() as u32, 1, |x, _| {
        let v = values[x as usize];
        image::Rgba([v, v, v, 255])
    })
}

#[test]
fn gpu_a_colour_map_averages_in_linear_light_and_a_data_map_its_bytes() {
    let Some(f) = Fixture::or_skip() else {
        return;
    };
    let checker = image::RgbaImage::from_fn(2, 2, |x, y| match (x + y) % 2 {
        0 => image::Rgba([0, 0, 0, 0]),
        _ => image::Rgba([255, 255, 255, 255]),
    });
    let colour = f.level_one(TextureKind::Colour, &checker);
    let data = f.level_one(TextureKind::Data, &checker);
    let near = |a: &[u8], b: [u8; 4]| a.iter().zip(b).all(|(&x, y)| x.abs_diff(y) <= 1);
    assert!(near(&colour, [188, 188, 188, 128]), "colour mip {colour:?}");
    assert!(near(&data, [128, 128, 128, 128]), "data mip {data:?}");
}

#[test]
fn gpu_an_odd_side_averages_every_texel_it_covers() {
    let Some(f) = Fixture::or_skip() else {
        return;
    };
    let three = f.level_one(TextureKind::Data, &row(&[255, 0, 255]));
    assert!(three[0].abs_diff(170) <= 1, "3 → 1 gave {}", three[0]);
    let five = f.level_one(TextureKind::Data, &row(&[255, 0, 0, 0, 255]));
    for texel in [five[0], five[4]] {
        assert!(texel.abs_diff(102) <= 1, "5 → 2 gave {five:?}");
    }
}
