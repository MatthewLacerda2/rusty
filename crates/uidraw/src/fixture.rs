//! The UI drawn alone, over nothing: a device, the textures its scene names, one target a view.

use std::collections::HashMap;
use std::rc::Rc;

use glam::{Vec2, Vec3};

use crate::{texture_paths, UiBackdrops, UiFrame, UiGpu, UiRenderer, UiScreen, UiViewCache};
use rusty_asset::{sidecar::TextureSettings, MapRef};
use rusty_gpu::fullscreen::color_pass;
use rusty_gpu::headless::OFFSCREEN_FORMAT;
use rusty_gpu::ops::{self, CountedQueue as _, OpCounts, Staging};
use rusty_gpu::shaders::ShaderRegistry;
use rusty_gpu::test_gpu::{device_or_skip, Gpu};
use rusty_gpu::textures::{self, mips::full_chain_len, GpuTexture, MipGenerator, TextureKind};
use rusty_gpu::timing::{GpuPass, GpuTimer};
use rusty_scene::{Camera, Scene};

pub(crate) struct Stage {
    pub(crate) ui: UiRenderer,
    /// What the last frame asked of the GPU.
    pub(crate) ops: OpCounts,
    loaded: HashMap<MapRef, Rc<GpuTexture>>,
    layout: wgpu::BindGroupLayout,
    mips: MipGenerator,
    timer: GpuTimer,
    staging: Staging,
    // Declared last: its slot frees after everything made from it.
    gpu: Gpu,
}

impl Stage {
    /// Holds a headless budget slot until dropped: never park it in a static.
    pub(crate) fn or_skip() -> Option<Self> {
        let gpu = device_or_skip()?;
        let (device, staging) = (&gpu.device, Staging::new(&gpu.device));
        let mut registry = ShaderRegistry::new(rusty_shadergen::engine_shader_dir());
        Some(Self {
            ui: UiRenderer::new(device, (&gpu.queue, &staging), &mut registry),
            ops: OpCounts::default(),
            loaded: HashMap::new(),
            layout: rusty_gpu::layout_entries::create_texture_layout(device),
            mips: MipGenerator::new(device, &mut registry),
            timer: GpuTimer::new(device, &gpu.queue),
            staging,
            gpu,
        })
    }

    fn bind(&mut self, maps: Vec<MapRef>) {
        for map in maps {
            if !self.loaded.contains_key(&map) {
                self.loaded.insert(map.clone(), self.load(&map));
            }
            let texture = Rc::clone(&self.loaded[&map]);
            (self.ui).bind_texture(&self.gpu.device, map.as_str(), texture);
        }
    }

    /// A render texture is white: no camera draws one here.
    fn load(&self, map: &MapRef) -> Rc<GpuTexture> {
        let (device, writes) = (&self.gpu.device, (&self.gpu.queue, &self.staging));
        let Some(image) = textures::open(map, TextureKind::Colour) else {
            return Rc::new(textures::create_white_texture(
                (device, writes),
                &self.layout,
            ));
        };
        let (w, h) = image.dimensions();
        let levels = (full_chain_len(w, h), true);
        let texture = textures::upload((device, writes), "UI Test", &image, levels);
        (self.mips).generate(device, writes.0, &texture, TextureKind::Colour);
        let settings = TextureSettings::default();
        let sampler = (textures::sampler(device, &settings), settings.filter_mode);
        let texture = (texture, textures::DATA_FORMAT);
        let made = textures::finalize_texture(device, &self.layout, texture, sampler, None);
        Rc::new(made)
    }
}

/// A view and its target, `side` pixels square.
pub(crate) struct Frames {
    pub(crate) cache: UiViewCache,
    side: u32,
    target: wgpu::Texture,
}

impl Frames {
    pub(crate) fn new(stage: &Stage, side: u32) -> Self {
        Self {
            cache: UiViewCache::default(),
            side,
            target: target(&stage.gpu.device, side),
        }
    }

    pub(crate) fn resize(&mut self, stage: &Stage, side: u32) {
        (self.side, self.target) = (side, target(&stage.gpu.device, side));
    }

    pub(crate) fn frame(&mut self, stage: &mut Stage, scene: &Scene) -> Vec<u8> {
        let camera = Camera::new(Vec3::new(0.0, 0.0, 5.0), -90.0, 0.0);
        let size = (self.side, self.side);
        let cache = &mut self.cache;
        let layout = stage.ui.lay_out(cache, scene, &camera, size);
        stage.bind(texture_paths(scene, &layout));
        ops::take();
        let Gpu { device, queue, .. } = &stage.gpu;
        let gpu = UiGpu {
            device,
            writes: (queue, &stage.staging),
            timer: &stage.timer,
        };
        let loaded = &stage.loaded;
        let texture_size = |path: &str| {
            let (w, h) = loaded.get(path)?.source_size;
            Some(Vec2::new(w as f32, h as f32))
        };
        let frame = UiFrame {
            scene,
            layout: &layout,
            size,
            texture_size: &texture_size,
            editor_mode: false,
        };
        let mut encoder = device.create_command_encoder(&Default::default());
        let view = self.target.create_view(&Default::default());
        let clear = wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT);
        let label = ("UI Test Clear", gpu.timer, GpuPass::Ui);
        drop(color_pass(&mut encoder, label, &view, clear));
        stage.ui.prepare(gpu, &mut encoder, cache, frame);
        let format = self.target.format();
        let screen = UiScreen {
            target: &view,
            format,
            size,
            backdrop: UiBackdrops {
                format: OFFSCREEN_FORMAT,
                divisor: 2,
            },
        };
        let none = |_: &mut wgpu::CommandEncoder, _: &wgpu::TextureView| {
            unreachable!("no scene here has a backdrop filter")
        };
        (stage.ui).draw_screen(gpu, &mut encoder, cache, screen, none);
        queue.counted_submit([encoder.finish()]);
        stage.ops = ops::take();
        rusty_gpu::readback::read_texture_rgba8(device, queue, &self.target, size.0, size.1)
    }
}

/// As `RenderView`'s own, through its non-sRGB twin.
fn target(device: &wgpu::Device, side: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("UI Test Target"),
        size: textures::extent(side, side),
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: OFFSCREEN_FORMAT.remove_srgb_suffix(),
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}
