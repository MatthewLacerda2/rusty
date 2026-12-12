//! The frame's stages around the cameras, run from a declared list as the camera stages
//! are; `CAPTURE_PASSES` draws a bake's cube face.

pub(crate) mod passes;
mod stages;

use crate::gpu::commands::Commands;
use crate::{RenderView, Renderer, ScreenStack, TextureCamera};
use rusty_scene::{Camera, Scene};

pub(crate) use passes::{CAPTURE_PASSES, FRAME_PASSES};

pub(crate) type FramePass = fn(&mut Renderer, &mut RenderView, &mut FrameCtx);

pub(crate) struct FrameCtx<'a> {
    pub scene: &'a Scene,
    /// Posed: the screen stack's base.
    pub camera: Camera,
    pub output: &'a wgpu::TextureView,
    pub editor_mode: bool,
    pub capture: bool,
    pub textures: Vec<TextureCamera>,
    pub screen: ScreenStack,
    /// Whose volume sets the shadows.
    pub shadow_source: Option<u32>,
    /// Opened by the first stage recording into it.
    pub commands: Option<Commands>,
    pub scaled: Option<wgpu::TextureView>,
    pub taa_on: bool,
}

impl<'a> FrameCtx<'a> {
    pub(crate) fn new(
        scene: &'a Scene,
        camera: Camera,
        output: &'a wgpu::TextureView,
        (editor_mode, textures): (bool, Vec<TextureCamera>),
    ) -> Self {
        Self {
            scene,
            screen: ScreenStack {
                cameras: Vec::new(),
                entities: Vec::new(),
                base_id: None,
            },
            camera,
            output,
            editor_mode,
            capture: false,
            textures,
            shadow_source: None,
            commands: None,
            scaled: None,
            taa_on: false,
        }
    }

    /// Lit by the main camera's shadow settings, not the capture's.
    pub(crate) fn capture(
        scene: &'a Scene,
        camera: &Camera,
        output: &'a wgpu::TextureView,
    ) -> Self {
        let mut ctx = Self::new(scene, camera.clone(), output, (false, Vec::new()));
        ctx.capture = true;
        ctx.screen = ScreenStack {
            cameras: vec![camera.clone()],
            entities: vec![None],
            base_id: None,
        };
        ctx.shadow_source = rusty_scene::camera::main_camera(scene);
        ctx
    }

    fn open(&mut self, r: &Renderer) -> &mut Commands {
        let label = match self.capture {
            true => "Capture Encoder",
            false => "Frame Encoder",
        };
        (self.commands).get_or_insert_with(|| Commands::new(&r.device, &r.queue, label))
    }

    fn take(&mut self) -> Commands {
        (self.commands.take()).expect("an earlier stage opened the frame's recording")
    }
}

impl Renderer {
    pub(crate) fn run_frame(
        &mut self,
        view: &mut RenderView,
        ctx: &mut FrameCtx,
        (list, stages): (&'static str, &[passes::FrameStage]),
    ) {
        for stage in stages {
            let tags = || self.frame_tags(view);
            let watch = super::graph::written::watch((list, stage.name), stage.access, tags);
            (stage.run)(self, view, ctx);
            drop(watch);
        }
    }
}

#[cfg(test)]
mod tests;
