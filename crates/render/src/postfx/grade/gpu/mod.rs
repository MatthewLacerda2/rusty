mod analytic;
mod clamp;
mod contrast;
mod hue;
mod knobs;
mod lookup;
mod saturation;

use crate::gpu::commands::Commands;
use crate::gpu::ops::CountedDevice as _;
use crate::gpu::shaders::ShaderRegistry;
use crate::gpu::DEPTH_FORMAT;
use crate::postfx::effects::{all, EffectCx};
use crate::postfx::params::PostSource;
use crate::postfx::{PostFx, PostFxContext, PostParams, HDR_FORMAT};
use crate::timing::GpuTimer;
use crate::{readback, Renderer, OFFSCREEN_FORMAT};
use rusty_components::{CameraComponent, ExposureMode, PostProcessingComponent};
use rusty_core::settings::graphics_options::{GraphicsOption, GraphicsOptions};
use rusty_core::settings::GraphicsSettings;

pub(in crate::postfx) const W: u32 = 64;

pub(in crate::postfx) struct Chain {
    pub(in crate::postfx) r: Renderer,
    pub(in crate::postfx) pfx: PostFx,
    out: wgpu::Texture,
}

pub(in crate::postfx) fn chain() -> Option<Chain> {
    let r = crate::test_gpu::headless_or_skip(W, 1)?;
    let mut registry = ShaderRegistry::new(rusty_shadergen::engine_shader_dir());
    let pfx = PostFx::new(&r.device, W, 1, OFFSCREEN_FORMAT, (&mut registry, all()));
    let out = texture(&r.device, OFFSCREEN_FORMAT, wgpu::TextureUsages::COPY_SRC);
    Some(Chain { r, pfx, out })
}

pub(in crate::postfx) fn exposure(ev: f32, mode: ExposureMode) -> PostProcessingComponent {
    let mut vc = rusty_scene::create::default_post_processing();
    (vc.exposure.fixed_ev, vc.exposure.mode) = (ev, mode);
    vc
}

impl Chain {
    pub(in crate::postfx) fn run(
        &mut self,
        row: &[[f32; 3]],
        ev: f32,
        grade: Option<&PostProcessingComponent>,
    ) -> Vec<[u8; 4]> {
        self.write_row(row);
        let gpu = (&self.r.device, (&self.r.queue, &self.r.staging));
        let bake = &mut self.r.grade_bake;
        self.pfx.grade.prepare(gpu, bake, grade);
        self.composite(&exposure(ev, ExposureMode::Fixed))
    }

    pub(in crate::postfx) fn write_row(&mut self, row: &[[f32; 3]]) {
        assert_eq!(row.len(), W as usize);
        let texels: Vec<u16> = row
            .iter()
            .flat_map(|c| [c[0], c[1], c[2], 1.0])
            .map(f16)
            .collect();
        self.r.queue.write_texture(
            self.pfx.scene_hdr.texture.as_image_copy(),
            bytemuck::cast_slice(&texels),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(W * 8),
                rows_per_image: None,
            },
            self.pfx.scene_hdr.texture.size(),
        );
    }

    pub(in crate::postfx) fn composite(&mut self, vc: &PostProcessingComponent) -> Vec<[u8; 4]> {
        let (device, queue) = (&self.r.device, &self.r.queue);
        let depth = texture(device, DEPTH_FORMAT, wgpu::TextureUsages::empty());
        let sky = texture(device, HDR_FORMAT, wgpu::TextureUsages::empty());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor::default());
        let view = |t: &wgpu::Texture| t.create_view(&Default::default());
        let (depth, sky, out) = (view(&depth), view(&sky), view(&self.out));
        let timer = GpuTimer::disabled();
        let ctx = PostFxContext {
            depth_view: &depth,
            skybox: (&sky, &sampler),
            output: &out,
            timer: &timer,
            passes: &self.r.post_passes.chain,
        };
        let camera = CameraComponent {
            fxaa_active: false,
            ..Default::default()
        };
        let mut options = GraphicsOptions::default();
        for option in GraphicsOption::ALL {
            options.set(option, false);
        }
        let cx = EffectCx {
            post: PostSource {
                camera: Some(&camera),
                volume: Some(vc),
            },
            graphics: GraphicsSettings {
                options,
                ..Default::default()
            },
            full: true,
        };
        let mut commands = Commands::new(device, queue, "Grade Test");
        let frame = (&cx, PostParams::default());
        self.pfx.run((device, queue), &mut commands, ctx, frame);
        commands.send();
        let bytes = readback::read_texture_rgba8(device, queue, &self.out, W, 1);
        bytes.chunks(4).map(|p| [p[0], p[1], p[2], p[3]]).collect()
    }
}

fn texture(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.counted_texture(&wgpu::TextureDescriptor {
        label: Some("Grade test"),
        size: wgpu::Extent3d {
            width: W,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: usage
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    })
}

fn f16_value(v: f32) -> f32 {
    if v == 0.0 {
        return 0.0;
    }
    let h = u32::from(f16(v));
    let (exp, mantissa) = ((h >> 10) as i32 - 15, (h & 0x3ff) as f32 / 1024.0);
    (1.0 + mantissa) * (exp as f32).exp2()
}

pub(in crate::postfx) fn f16(v: f32) -> u16 {
    if v == 0.0 {
        return 0;
    }
    let bits = v.to_bits();
    let exp = ((bits >> 23) & 0xff) as i32 - 127 + 15;
    assert!((1..31).contains(&exp), "{v} is outside half range");
    ((exp as u32) << 10 | ((bits >> 13) & 0x3ff)) as u16
}
