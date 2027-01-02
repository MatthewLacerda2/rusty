//! What the renderer hands the UI's drawing, [`rusty_uidraw`], and the tests that need a whole
//! renderer.

pub(crate) use rusty_uidraw::*;

use std::rc::Rc;

use glam::{Mat4, Vec2};

use crate::gpu::commands::Commands;
use crate::gpu::uniforms::FogUniform;
use crate::postfx::PostFxContext;
use crate::{RenderView, Renderer};
use rusty_scene::{Camera, Scene};
use rusty_ui::UiLayout;

/// Borrows the renderer's fields one by one, so its `ui_renderer` stays free.
macro_rules! ui_gpu {
    ($r:expr) => {
        UiGpu {
            device: &$r.device,
            writes: (&$r.queue, &$r.staging),
            timer: &$r.gpu_timer,
        }
    };
}

impl Renderer {
    /// The sim's `ScreenSize::textures`, set before each render, so what draws is what the sim
    /// hit-tests.
    pub fn set_ui_textures(&mut self, textures: Rc<rusty_ui::TextureSizes>) {
        self.ui_renderer.set_textures(textures);
    }

    /// The frame's non-sRGB twin if configured, else the frame; hand it to
    /// `RenderView::set_ui_output`.
    pub fn surface_ui_view(
        &self,
        frame: &wgpu::Texture,
    ) -> (wgpu::TextureView, wgpu::TextureFormat) {
        let format = self
            .config
            .view_formats
            .first()
            .copied()
            .unwrap_or(self.config.format);
        let view = frame.create_view(&wgpu::TextureViewDescriptor {
            format: Some(format),
            ..Default::default()
        });
        (view, format)
    }

    pub(crate) fn prepare_ui(
        &mut self,
        commands: &mut Commands,
        view: &mut RenderView,
        scene: &Scene,
        camera: &Camera,
        editor_mode: bool,
    ) {
        let size = pixels(view);
        let layout = (self.ui_renderer).lay_out(&mut view.ui, scene, camera, size);
        self.lap("ui.layout");
        self.bind_ui_textures(scene, &layout);
        self.lap("ui.textures");
        let textures = &self.gpu_textures;
        let texture_size = |p: &str| {
            // Source pixels, as the sim lays out with: an import's Max Size may shrink the upload.
            let (w, h) = textures.get(p)?.source_size;
            Some(Vec2::new(w as f32, h as f32))
        };
        let frame = UiFrame {
            scene,
            layout: &layout,
            size,
            texture_size: &texture_size,
            editor_mode,
        };
        (self.ui_renderer).prepare(ui_gpu!(self), commands.encoder(), &mut view.ui, frame);
    }

    fn bind_ui_textures(&mut self, scene: &Scene, layout: &UiLayout) {
        let due = self.notes_due();
        for path in texture_paths(scene, layout) {
            let tex = self.load_texture(&path);
            let rebuilt = (self.ui_renderer).bind_texture(&self.device, path.as_str(), tex);
            if due || rebuilt {
                self.note_map(scene.id(), path.as_str());
            }
        }
    }

    pub(crate) fn draw_ui(&mut self, commands: &mut Commands, view: &mut RenderView) {
        let Some((target, format)) = view.take_ui_target() else {
            return;
        };
        let sky = self.sky_panorama();
        let sky = (sky.view.clone(), sky.sampler.clone());
        let screen = UiScreen {
            target: &target,
            format,
            size: pixels(view),
            backdrop: UiBackdrops {
                format: view.post_fx.output_format(),
                divisor: self.quality.backdrop_divisor(),
            },
        };
        let gpu = ui_gpu!(self);
        let (post_fx, depth_view, passes) =
            (&view.post_fx, &view.depth_view, &self.post_passes.chain);
        let composite = |encoder: &mut wgpu::CommandEncoder, output: &wgpu::TextureView| {
            let ctx = PostFxContext {
                depth_view,
                skybox: (&sky.0, &sky.1),
                output,
                timer: gpu.timer,
                passes,
            };
            post_fx.composite_into(gpu.device, encoder, ctx);
        };
        (self.ui_renderer).draw_screen(gpu, commands.encoder(), &mut view.ui, screen, composite);
    }

    /// `view_proj` is `CameraCtx::view_proj`.
    pub(crate) fn draw_world_ui(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        view: &mut RenderView,
        camera: &Camera,
        view_proj: Mat4,
        fog: FogUniform,
    ) {
        let camera = UiCamera {
            camera,
            view_proj,
            fog,
            colour: &view.post_fx.scene_hdr.view,
            depth: &view.depth_view,
        };
        (self.ui_renderer).draw_world(ui_gpu!(self), encoder, &mut view.ui, camera);
    }
}

fn pixels(view: &RenderView) -> (u32, u32) {
    let size = view.size();
    (size.width, size.height)
}

#[cfg(test)]
mod draw_tests;
#[cfg(test)]
mod outline_gpu_tests;
