//! The frame's stages around the cameras, run from a declared list as the camera stages
//! are; `CAPTURE_PASSES` draws a bake's cube face.

pub(crate) mod passes;
mod stages;

use crate::gpu::commands::Commands;
use crate::lod::LodSelection;
use crate::{RenderView, Renderer, ScreenStack, TextureCamera};
use rusty_scene::{Camera, Scene};

pub(crate) use passes::{CAPTURE_PASSES, FRAME_PASSES};

pub(crate) type FramePass = fn(&mut Renderer, &mut RenderView, &mut FrameCtx);

pub(crate) struct FrameCtx<'a> {
    pub scene: &'a Scene,
    /// Posed: the screen stack's base.
    pub camera: Camera,
    /// `None` in a capture, read from the HDR target.
    pub output: Option<&'a wgpu::TextureView>,
    pub editor_mode: bool,
    pub capture: bool,
    pub textures: Vec<TextureCamera>,
    pub screen: ScreenStack,
    /// The base camera's, from the shadows' stage to its own.
    pub lod: Option<LodSelection>,
    /// Whose volume sets the shadows.
    pub shadow_source: Option<u32>,
    /// Opened by the first stage recording into it.
    pub commands: Option<Commands>,
    pub scaled: Option<wgpu::TextureView>,
    pub taa_on: bool,
    /// The tree the `Static` particle emitters trace, from the tree's stage to theirs.
    pub particle_rays: Option<crate::passes::particles::gpu::rays::Rays>,
}

impl<'a> FrameCtx<'a> {
    pub(crate) fn new(
        scene: &'a Scene,
        camera: Camera,
        output: &'a wgpu::TextureView,
        (editor_mode, textures): (bool, Vec<TextureCamera>),
    ) -> Self {
        Self {
            output: Some(output),
            editor_mode,
            textures,
            ..Self::bare(scene, camera)
        }
    }

    fn bare(scene: &'a Scene, camera: Camera) -> Self {
        Self {
            scene,
            screen: ScreenStack {
                cameras: Vec::new(),
                entities: Vec::new(),
                base_id: None,
            },
            camera,
            output: None,
            editor_mode: false,
            capture: false,
            textures: Vec::new(),
            lod: None,
            shadow_source: None,
            commands: None,
            scaled: None,
            taa_on: false,
            particle_rays: None,
        }
    }

    /// Lit by the main camera's shadow settings, not the capture's.
    pub(crate) fn capture(scene: &'a Scene, camera: &Camera) -> Self {
        Self {
            capture: true,
            screen: ScreenStack {
                cameras: vec![camera.clone()],
                entities: vec![None],
                base_id: None,
            },
            shadow_source: rusty_scene::camera::main_camera(scene),
            ..Self::bare(scene, camera.clone())
        }
    }

    fn open(&mut self, r: &Renderer) -> &mut Commands {
        let label = match self.capture {
            true => "Capture Encoder",
            false => "Frame Encoder",
        };
        (self.commands).get_or_insert_with(|| Commands::new(&r.device, &r.queue, label))
    }

    pub(super) fn take(&mut self) -> Commands {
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
