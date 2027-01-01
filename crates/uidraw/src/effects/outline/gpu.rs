use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use super::silhouette::silhouette_pipeline;
use super::Silhouette;
use crate::cache::UiViewCache;
use crate::effects::blur::fullscreen;
use crate::mesh::UiSource;
use crate::{UiGpu, UiRenderer};
use rusty_gpu::fullscreen::Fullscreen;
use rusty_gpu::ops::CountedDevice as _;
use rusty_gpu::pipelines::LazyPipeline;

/// Red: the blurred alpha. Green: the picture's alpha, which cuts the glow. Half floats: eight
/// bits band on a world canvas, whose faint glow blends in linear light.
pub(super) const KEPT: wgpu::TextureFormat = wgpu::TextureFormat::Rg16Float;
const SCRATCH: wgpu::TextureFormat = wgpu::TextureFormat::R16Float;

pub(crate) struct OutlinePipelines {
    pub(super) silhouette: LazyPipeline,
    down: LazyPipeline,
    up: LazyPipeline,
    /// The last `up`, into a kept target's red alone.
    finish: LazyPipeline,
}

impl OutlinePipelines {
    pub(crate) fn new(
        device: &wgpu::Device,
        (ui, blur): (&wgpu::ShaderModule, &wgpu::ShaderModule),
        source: &wgpu::BindGroupLayout,
    ) -> Self {
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("UI Outline Layout"),
            bind_group_layouts: &[Some(source)],
            immediate_size: 0,
        });
        let pass = |fs: &'static str, format, write_mask| {
            let (shader, layout) = (blur.clone(), layout.clone());
            LazyPipeline::new(device, move |device| {
                let pass = Fullscreen {
                    label: "UI Outline Blur Pipeline",
                    shader: &shader,
                    layout: &layout,
                    vs: "vs_full",
                    fs,
                };
                let target = wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask,
                };
                pass.colour(device, &[Some(target)])
            })
        };
        let (shader, silhouette_layout) = (ui.clone(), layout.clone());
        Self {
            silhouette: LazyPipeline::new(device, move |device| {
                silhouette_pipeline(device, &shader, &silhouette_layout)
            }),
            down: pass("fs_down", SCRATCH, wgpu::ColorWrites::ALL),
            up: pass("fs_up", SCRATCH, wgpu::ColorWrites::ALL),
            finish: pass("fs_up", KEPT, wgpu::ColorWrites::RED),
        }
    }

    pub(crate) fn lazy(&self) -> impl Iterator<Item = &LazyPipeline> {
        [&self.silhouette, &self.down, &self.up, &self.finish].into_iter()
    }
}

type Load<'a> = (&'a wgpu::TextureView, wgpu::LoadOp<wgpu::Color>);

struct Target {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    group: wgpu::BindGroup,
}

struct Kept {
    from: Option<wgpu::TextureView>,
    target: Target,
}

#[derive(Default)]
pub(crate) struct Outlines {
    kept: HashMap<Rc<Silhouette>, Kept>,
    /// Last frame's scratch: an outline that changes every frame reuses it, a still HUD holds none.
    scratch: Vec<Target>,
}

impl Outlines {
    pub(crate) fn group(&self, of: &Silhouette) -> Option<&wgpu::BindGroup> {
        self.kept.get(of).map(|k| &k.target.group)
    }

    #[cfg(test)]
    pub(crate) fn held(&self) -> (usize, usize) {
        (self.kept.len(), self.scratch.len())
    }
}

fn wanted(cache: &UiViewCache) -> HashSet<Rc<Silhouette>> {
    let canvases = cache.canvases().iter();
    let sources = canvases.flat_map(|c| c.mesh.batches.iter().map(|b| &b.source));
    let outline = |s: &UiSource| match s {
        UiSource::Outline(s) => Some(Rc::clone(s)),
        _ => None,
    };
    sources.filter_map(outline).collect()
}

/// Targets free to draw into: `used` is what a blur already made this frame drew through.
struct Pool {
    released: Vec<Target>,
    used: Vec<Target>,
}

impl UiRenderer {
    pub(crate) fn blur_outlines(
        &self,
        gpu: UiGpu,
        encoder: &mut wgpu::CommandEncoder,
        cache: &mut UiViewCache,
    ) {
        let wanted = wanted(cache);
        let outlines = &mut cache.effects.outlines;
        let mut old = std::mem::take(&mut outlines.kept);
        let mut pool = Pool {
            released: std::mem::take(&mut outlines.scratch),
            used: Vec::new(),
        };
        let mut due = Vec::new();
        for silhouette in wanted {
            let path = silhouette.texture.as_ref();
            let source = path.and_then(|p| self.textures.get(p));
            let from = source.map(|(t, _)| t.view.clone());
            match old.remove(&silhouette) {
                Some(kept) if kept.from == from => _ = outlines.kept.insert(silhouette, kept),
                stale => {
                    pool.released.extend(stale.map(|k| k.target));
                    due.push((silhouette, from));
                }
            }
        }
        pool.released.extend(old.into_values().map(|k| k.target));
        let mut passes = 0;
        for (silhouette, from) in due {
            let target = self.blur_outline(gpu, encoder, &silhouette, &mut pool);
            passes += 1 + 2 * silhouette.levels;
            outlines.kept.insert(silhouette, Kept { from, target });
        }
        outlines.scratch = pool.used;
        cache.effects.outline_passes = passes;
    }

    fn outline_target(
        &self,
        device: &wgpu::Device,
        pool: &mut Pool,
        format: wgpu::TextureFormat,
        (width, height): (u32, u32),
    ) -> Target {
        let fits = |t: &Target| {
            (t.texture.format(), t.texture.width(), t.texture.height()) == (format, width, height)
        };
        for free in [&mut pool.used, &mut pool.released] {
            if let Some(i) = free.iter().position(fits) {
                return free.swap_remove(i);
            }
        }
        let texture = device.counted_texture(&wgpu::TextureDescriptor {
            label: Some("UI Outline Blur"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let group = crate::renderer::bind(device, &self.layout, &view, &self.sampler);
        Target {
            texture,
            view,
            group,
        }
    }

    fn blur_outline(
        &self,
        gpu: UiGpu,
        encoder: &mut wgpu::CommandEncoder,
        of: &Silhouette,
        pool: &mut Pool,
    ) -> Target {
        let pipelines = &self.outlines;
        let (width, height) = of.size;
        let kept = self.outline_target(gpu.device, pool, KEPT, of.size);
        self.draw_silhouette(gpu, encoder, of, &kept.view);
        let clear = wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT);
        let mut run = |pipeline: &LazyPipeline, from: &Target, to: Load| {
            fullscreen(encoder, (pipeline.get(), gpu.timer), &from.group, to);
        };
        let mut chain: Vec<Target> = Vec::new();
        for level in 1..=of.levels {
            let to =
                self.outline_target(gpu.device, pool, SCRATCH, (width >> level, height >> level));
            run(
                &pipelines.down,
                chain.last().unwrap_or(&kept),
                (&to.view, clear),
            );
            chain.push(to);
        }
        // Back up through the same targets: a level's down is spent once the next was made of it.
        while let Some(from) = chain.pop() {
            match chain.last() {
                Some(to) => run(&pipelines.up, &from, (&to.view, clear)),
                None => run(&pipelines.finish, &from, (&kept.view, wgpu::LoadOp::Load)),
            }
            pool.used.push(from);
        }
        kept
    }
}
