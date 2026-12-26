use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use bytemuck::Zeroable as _;
use wgpu::util::DeviceExt as _;

use super::Silhouette;
use crate::gpu::fullscreen::{color_pass, Fullscreen};
use crate::gpu::ops::CountedDevice as _;
use crate::gpu::pipelines::LazyPipeline;
use crate::timing::GpuPass;
use crate::ui::cache::UiViewCache;
use crate::ui::effects::blur::fullscreen;
use crate::ui::mesh::UiSource;
use crate::ui::pipeline::SOURCE_GROUP;
use crate::ui::vertex::{vertex_layout, UiVertex};
use crate::Renderer;

/// Red: the blurred alpha. Green: the sharp one. Half floats: eight bits band on a world
/// canvas, whose faint glow blends in linear light.
const KEPT: wgpu::TextureFormat = wgpu::TextureFormat::Rg16Float;
const SCRATCH: wgpu::TextureFormat = wgpu::TextureFormat::R16Float;

pub(crate) struct OutlinePipelines {
    silhouette: LazyPipeline,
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

fn silhouette_pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("UI Outline Pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[Some(vertex_layout())],
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_silhouette"),
            compilation_options: Default::default(),
            targets: &[Some(KEPT.into())],
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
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

impl Renderer {
    pub(crate) fn blur_outlines(
        &self,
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
            let source = path.and_then(|p| self.ui_renderer.textures.get(p));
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
            let target = self.blur_outline(encoder, &silhouette, &mut pool);
            passes += 1 + 2 * silhouette.levels;
            outlines.kept.insert(silhouette, Kept { from, target });
        }
        outlines.scratch = pool.used;
        cache.effects.outline_passes = passes;
    }

    fn outline_target(
        &self,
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
        let texture = self.device.counted_texture(&wgpu::TextureDescriptor {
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
        let ui = &self.ui_renderer;
        let group = crate::ui::bind(&self.device, &ui.layout, &view, &ui.sampler);
        Target {
            texture,
            view,
            group,
        }
    }

    fn blur_outline(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        of: &Silhouette,
        pool: &mut Pool,
    ) -> Target {
        let pipelines = &self.ui_renderer.outlines;
        let (width, height) = of.size;
        let kept = self.outline_target(pool, KEPT, of.size);
        self.draw_silhouette(encoder, of, &kept.view);
        let clear = wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT);
        let mut run = |pipeline: &LazyPipeline, from: &Target, to: Load| {
            fullscreen(encoder, (pipeline.get(), &self.gpu_timer), &from.group, to);
        };
        let mut chain: Vec<Target> = Vec::new();
        for level in 1..=of.levels {
            let to = self.outline_target(pool, SCRATCH, (width >> level, height >> level));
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

    fn draw_silhouette(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        of: &Silhouette,
        target: &wgpu::TextureView,
    ) {
        let vertex = |c: &[u32; 4]| {
            let [x, y, u, v] = c.map(f32::from_bits);
            UiVertex {
                pos: [x, y],
                uv: [u, v],
                ..UiVertex::zeroed()
            }
        };
        let vertices: Vec<UiVertex> = of.corners.iter().map(vertex).collect();
        let buffer = (self.device).create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("UI Outline Vertices"),
            contents: bytemuck::cast_slice(&vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let ui = &self.ui_renderer;
        let path = of.texture.as_ref();
        let source = path.and_then(|p| ui.textures.get(p)).map(|(_, g)| g);
        let clear = wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT);
        let label = ("UI Outline Pass", &self.gpu_timer, GpuPass::Ui);
        let mut pass = color_pass(encoder, label, target, clear);
        pass.set_pipeline(ui.outlines.silhouette.get());
        pass.set_vertex_buffer(0, buffer.slice(..));
        pass.set_bind_group(SOURCE_GROUP, source.unwrap_or(&ui.white), &[]);
        pass.draw(0..vertices.len() as u32, 0..1);
    }
}
