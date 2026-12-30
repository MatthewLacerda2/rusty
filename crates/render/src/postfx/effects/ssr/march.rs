//! SSR's march (`postfx/ssr_trace.wgsl`), and the targets it needs below full resolution.

use super::pass::{SsrParams, INPUTS, TRACED};
use super::rays::ray_size;
use super::record::{begin, opaque_target, pipeline_layout, target};
use crate::gpu::bind_entry as entry;
use crate::gpu::fullscreen::Fullscreen;
use crate::gpu::ops::CountedDevice as _;
use crate::gpu::pipelines::LazyPipeline;
use crate::gpu::shaders::ShaderRegistry;
use crate::postfx::{PostFx, HDR_FORMAT};
use crate::timing::{GpuPass, GpuTimer};

pub(crate) struct March {
    trace: LazyPipeline,
    blocks: LazyPipeline,
    gather: LazyPipeline,
    mirrors: LazyPipeline,
}

impl March {
    pub(super) fn new(
        device: &wgpu::Device,
        registry: &mut ShaderRegistry,
        [inputs, traced]: [&wgpu::BindGroupLayout; 2],
    ) -> Self {
        let shader = registry.load(device, "postfx/ssr_trace.wgsl", "SSR Trace Shader");
        let pipeline = |label: &'static str, fs: &'static str, groups: &[_]| {
            let (shader, layout) = (shader.clone(), pipeline_layout(device, groups));
            LazyPipeline::new(device, move |device| {
                let targets = [HDR_FORMAT; 2].map(|f| Some(opaque_target(f)));
                Fullscreen {
                    label,
                    shader: &shader,
                    layout: &layout,
                    vs: "vs_fullscreen",
                    fs,
                }
                .colour(device, &targets)
            })
        };
        Self {
            trace: pipeline("SSR Trace Pipeline", "fs_trace", &[inputs]),
            blocks: pipeline("SSR Blocks Pipeline", "fs_blocks", &[inputs]),
            gather: pipeline("SSR Gather Pipeline", "fs_gather", &[inputs, traced]),
            mirrors: pipeline("SSR Mirrors Pipeline", "fs_mirrors", &[inputs]),
        }
    }

    pub(super) fn lazy_pipelines(&self) -> [&LazyPipeline; 4] {
        [&self.trace, &self.blocks, &self.gather, &self.mirrors]
    }

    /// Writes `into`, at full size whatever the divisor.
    pub(super) fn record(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        (inputs, blocks): (&wgpu::BindGroup, Option<&Blocks>),
        into: [&wgpu::TextureView; 2],
        timer: &GpuTimer,
    ) {
        // Cleared: a pixel that takes no SSR is discarded, so it traced nothing.
        let clear = wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT);
        let into = into.map(|v| (v, clear));
        let Some(b) = blocks else {
            let mut pass = begin(encoder, "SSR Trace", &into, timer.writes(GpuPass::Ssr));
            pass.set_bind_group(INPUTS, inputs, &[]);
            pass.set_pipeline(self.trace.get());
            pass.draw(0..3, 0..1);
            return;
        };
        let (open, close) = timer.render_span(GpuPass::Ssr);
        {
            let targets = [(&*b.hits, clear), (&*b.spread, clear)];
            let mut pass = begin(encoder, "SSR Trace Blocks", &targets, open);
            pass.set_bind_group(INPUTS, inputs, &[]);
            pass.set_pipeline(self.blocks.get());
            pass.draw(0..3, 0..1);
        }
        let mut pass = begin(encoder, "SSR Gather", &into, close);
        pass.set_bind_group(INPUTS, inputs, &[]);
        pass.set_bind_group(TRACED, &b.group, &[]);
        pass.set_pipeline(self.gather.get());
        pass.draw(0..3, 0..1);
        pass.set_pipeline(self.mirrors.get());
        pass.draw(0..3, 0..1);
    }
}

/// The marched pixels' hits and spread, one a block.
pub(crate) struct Blocks {
    size: (u32, u32),
    divisor: u32,
    hits: crate::gpu::memory::TargetView,
    spread: crate::gpu::memory::TargetView,
    group: wgpu::BindGroup,
}

impl Blocks {
    fn new(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        size: (u32, u32),
        divisor: u32,
    ) -> Self {
        let small = ray_size(size, divisor);
        let [hits, spread] =
            ["SSR Block Hits", "SSR Block Spread"].map(|l| target(device, l, small, HDR_FORMAT));
        let view = wgpu::BindingResource::TextureView;
        let group = device.counted_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("SSR Blocks Bind Group"),
            layout,
            entries: &[entry(0, view(&hits)), entry(1, view(&spread))],
        });
        Self {
            size,
            divisor,
            hits,
            spread,
            group,
        }
    }
}

impl PostFx {
    /// Held only while the march runs below full resolution.
    pub(super) fn fit_blocks(
        &mut self,
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        divisor: u32,
    ) {
        let size = self.full_size;
        let held = self.targets.get::<Blocks>();
        if held.is_some_and(|b| (b.size, b.divisor) != (size, divisor)) || divisor <= 1 {
            self.targets.remove::<Blocks>();
        }
        if divisor > 1 {
            (self.targets).get_or(|| Blocks::new(device, layout, size, divisor));
        }
    }

    #[cfg(test)]
    pub(crate) fn ssr_blocks(&self) -> Option<(u32, u32)> {
        let b = self.targets.get::<Blocks>()?;
        Some(ray_size(b.size, b.divisor))
    }
}

/// The pixel of a block of `divisor` a side marched on the history's `frame`, counted along the
/// block's rows: every one once in `divisor²` frames.
pub(super) fn marched_pixel(divisor: u32, frame: u32) -> u32 {
    let pixels = divisor * divisor;
    (frame % pixels) * (divisor + 1) % pixels
}

/// The block's middle, which nothing gathering over frames marches.
pub(super) fn middle_pixel(divisor: u32) -> u32 {
    divisor / 2 * (divisor + 1)
}

impl SsrParams {
    pub(super) fn divisor(&self) -> u32 {
        self.march[2] as u32
    }

    /// Without a history to gather them, a moving pattern would only flicker.
    pub(super) fn marching(&mut self, frame: u32) {
        self.march[3] = marched_pixel(self.divisor(), frame) as f32;
    }
}

#[cfg(test)]
mod tests {
    use super::{marched_pixel, middle_pixel};

    #[test]
    fn a_block_marches_each_of_its_pixels_once_a_cycle_and_the_same_ones_in_a_replay() {
        for divisor in 1..=4 {
            let cycle = divisor * divisor;
            let mut seen: Vec<u32> = (0..cycle).map(|f| marched_pixel(divisor, f)).collect();
            assert_eq!(marched_pixel(divisor, cycle), seen[0], "it repeats");
            seen.sort_unstable();
            assert_eq!(seen, (0..cycle).collect::<Vec<_>>(), "divisor {divisor}");
            assert!(middle_pixel(divisor) < cycle);
        }
        assert_eq!([0, 1, 2, 3].map(|f| marched_pixel(2, f)), [0, 3, 2, 1]);
        assert!(marched_pixel(4, u32::MAX) < 16, "no overflow");
    }
}
