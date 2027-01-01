use std::rc::Rc;

use glam::Vec2;

use crate::cache::{CanvasGpu, CanvasPlace, UiViewCache};
use crate::effects::GroupKey;
use crate::mesh::UiBatch;
use crate::pipeline::{UiPass, BATCH_GROUP, SOURCE_GROUP};
use crate::UiRenderer;
use rusty_asset::MapRef;
use rusty_gpu::fullscreen::color_pass;
use rusty_gpu::ops::Writes;
use rusty_gpu::textures::GpuTexture;
use rusty_gpu::timing::{GpuPass, GpuTimer};
use rusty_scene::{Camera, Scene};
use rusty_ui::{CanvasSpace, UiLayout, UiView};

/// What the UI makes its resources and times its passes with.
#[derive(Clone, Copy)]
pub struct UiGpu<'a> {
    pub device: &'a wgpu::Device,
    pub writes: Writes<'a>,
    pub timer: &'a GpuTimer,
}

/// What a frame's meshes are made from.
pub struct UiFrame<'a> {
    pub scene: &'a Scene,
    /// [`UiRenderer::lay_out`]'s, its [`texture_paths`] bound.
    pub layout: &'a UiLayout,
    /// The view's, in pixels.
    pub size: (u32, u32),
    /// Source pixels, as the sim lays out with.
    pub texture_size: &'a dyn Fn(&str) -> Option<Vec2>,
    pub editor_mode: bool,
}

/// Where the screen canvases are drawn.
pub struct UiScreen<'a> {
    pub target: &'a wgpu::TextureView,
    pub format: wgpu::TextureFormat,
    /// The view's, in pixels.
    pub size: (u32, u32),
    pub backdrop: UiBackdrops,
}

#[derive(Clone, Copy)]
pub struct UiBackdrops {
    /// Of the picture the composite writes.
    pub format: wgpu::TextureFormat,
    /// The view's pixels to one of the blur's first level.
    pub divisor: u32,
}

impl UiRenderer {
    pub fn lay_out(
        &self,
        cache: &mut UiViewCache,
        scene: &Scene,
        camera: &Camera,
        size: (u32, u32),
    ) -> Rc<UiLayout> {
        (cache.uploads, cache.drawn) = (0, 0);
        let (_, _, w, h) = screen_box(cache, size);
        let screen = Vec2::new(w as f32, h as f32);
        let textures = Rc::clone(&self.texture_sizes);
        let ui_view = UiView::with_camera(screen, camera.clone(), textures);
        cache.layout.update(&scene.world, &ui_view)
    }

    pub fn prepare(
        &mut self,
        gpu: UiGpu,
        encoder: &mut wgpu::CommandEncoder,
        cache: &mut UiViewCache,
        frame: UiFrame,
    ) {
        let (_, _, w, h) = screen_box(cache, frame.size);
        let screen = Vec2::new(w as f32, h as f32);
        let (world, layout) = (&frame.scene.world, frame.layout);
        let overlay = !frame.editor_mode || cache.screen_in_editor;
        let wanted = |c: u32| overlay || world.canvas(c).is_some_and(|c| c.is_world_space());
        let looked = (frame.texture_size, &mut self.atlases);
        let meshes = (cache.kept).update((world, layout), screen, looked, &wanted);
        self.upload_atlases(gpu.device, gpu.writes);
        gpu.timer.lap("ui.mesh");
        let meshes = meshes
            .into_iter()
            .map(|m| {
                let place = CanvasPlace {
                    space: layout.space(m.canvas),
                    size: layout.get(m.canvas).map_or(Vec2::ONE, |r| r.rect.1),
                    layer: world.layer(m.canvas),
                };
                (m, place)
            })
            .collect();
        cache.sync(gpu.device, gpu.writes.0, meshes);
        gpu.timer.lap("ui.sync");
        self.prepare_shades(gpu, cache, frame.scene.ui_time);
        gpu.timer.lap("ui.shades");
        let (canvases, effects) = cache.canvases_and_effects();
        effects.upload_uniforms(gpu, canvases);
        gpu.timer.lap("ui.uniforms");
        self.render_masks(gpu, encoder, cache);
        self.blur_outlines(gpu, encoder, cache);
        gpu.timer.lap("ui.outlines");
    }

    /// `composite` draws the finished picture so far into the view it is given, for a backdrop
    /// to blur; it is called only when one is shown.
    pub fn draw_screen(
        &mut self,
        gpu: UiGpu,
        encoder: &mut wgpu::CommandEncoder,
        cache: &mut UiViewCache,
        screen: UiScreen,
        composite: impl FnOnce(&mut wgpu::CommandEncoder, &wgpu::TextureView),
    ) {
        let drawn = screen_canvases(cache).count();
        if drawn == 0 {
            return;
        }
        cache.drawn += drawn;
        self.ensure_pipeline(gpu.device, screen.format);
        self.shaders.ensure_screen(gpu.device, screen.format);
        gpu.timer.lap("ui.pipelines");
        self.run_backdrop_blur(gpu, encoder, cache, &screen, composite);
        gpu.timer.lap("ui.blur");
        let divisor = screen.backdrop.divisor;
        let batches = screen_canvases(cache).flat_map(|(_, c)| c.mesh.batches.iter());
        let keys: Vec<_> = batches.map(|b| screen_key(b, divisor)).collect();
        self.batch_groups(gpu.device, &mut cache.effects, keys);
        gpu.timer.lap("ui.groups");
        self.encode_screen(gpu, encoder, cache, &screen);
        gpu.timer.lap("ui.encode");
    }

    fn encode_screen(
        &self,
        gpu: UiGpu,
        encoder: &mut wgpu::CommandEncoder,
        cache: &UiViewCache,
        screen: &UiScreen,
    ) {
        let (x, y, width, height) = screen_box(cache, screen.size);
        let label = ("UI Pass", gpu.timer, GpuPass::Ui);
        let mut pass = color_pass(encoder, label, screen.target, wgpu::LoadOp::Load);
        pass.set_viewport(x as f32, y as f32, width as f32, height as f32, 0.0, 1.0);
        let mut bound = None;
        for (i, canvas) in screen_canvases(cache) {
            pass.set_vertex_buffer(0, canvas.buffer.slice(..));
            for (b, batch) in canvas.mesh.batches.iter().enumerate() {
                let at = (cache, i, b);
                if !self.bind_batch(&mut pass, at, UiPass::Screen(screen.format), &mut bound) {
                    continue;
                }
                let source = self.source_group(&cache.effects, &batch.source);
                pass.set_bind_group(SOURCE_GROUP, source, &[]);
                let group = (cache.effects).group(&screen_key(batch, screen.backdrop.divisor));
                pass.set_bind_group(BATCH_GROUP, group, &[cache.effects.batch_offset(i, b)]);
                let s = batch
                    .clip
                    .rect
                    .map_or((0, 0, width, height), |s| (s.x, s.y, s.w, s.h));
                pass.set_scissor_rect(x + s.0, y + s.1, s.2, s.3);
                pass.draw(batch.range.clone(), 0..1);
            }
        }
    }
}

fn screen_key(batch: &UiBatch, divisor: u32) -> GroupKey {
    GroupKey::of(batch, Some(divisor))
}

fn screen_canvases(cache: &UiViewCache) -> impl Iterator<Item = (usize, &CanvasGpu)> {
    let all = cache.canvases().iter().enumerate();
    all.filter(|(_, c)| c.place.space == CanvasSpace::Screen)
}

fn screen_box(cache: &UiViewCache, (width, height): (u32, u32)) -> (u32, u32, u32, u32) {
    let Some((x, y, w, h)) = cache.screen_box else {
        return (0, 0, width, height);
    };
    let (sw, sh) = (width.max(1), height.max(1));
    let (x, y) = (x.min(sw - 1), y.min(sh - 1));
    (x, y, w.clamp(1, sw - x), h.clamp(1, sh - y))
}

impl UiRenderer {
    /// Returns whether its bind group was made again.
    pub fn bind_texture(&mut self, device: &wgpu::Device, path: &str, tex: Rc<GpuTexture>) -> bool {
        let fresh = self
            .textures
            .get(path)
            .is_some_and(|(cached, _)| Rc::ptr_eq(cached, &tex));
        if !fresh {
            let sampler = self
                .image_samplers
                .entry(tex.filter)
                .or_insert_with(|| rusty_gpu::textures::ui_sampler(device, tex.filter));
            let group = crate::renderer::bind(device, &self.layout, &tex.view, sampler);
            self.textures.insert(path.to_string(), (tex, group));
        }
        !fresh
    }

    pub fn forget_textures(&mut self, gone: impl Fn(&str) -> bool) {
        self.textures.retain(|path, _| !gone(path));
    }
}

/// Every picture `layout` shows, each once.
pub fn texture_paths(scene: &Scene, layout: &UiLayout) -> Vec<MapRef> {
    let mut paths: Vec<MapRef> = layout
        .iter()
        .filter_map(|(id, _)| scene.world.image(id)?.shown_texture().cloned())
        .collect();
    paths.sort();
    paths.dedup();
    paths
}
