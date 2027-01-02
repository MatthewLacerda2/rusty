//! What an effect reads of its frame: plain values the renderer fills.

use super::ChainPasses;
use crate::params::{effect_runs, Gate, PostSource};
use rusty_components::PostProcessingComponent;
use rusty_core::settings::GraphicsSettings;
use rusty_gpu::frame::motion::HistoryKey;
use rusty_gpu::textures::GpuTexture;
use rusty_gpu::timing::GpuTimer;
use std::rc::Rc;

pub type Gpu<'a> = (&'a wgpu::Device, &'a wgpu::Queue);

#[derive(Clone, Copy)]
pub struct EffectCx<'a> {
    pub post: PostSource<'a>,
    pub graphics: GraphicsSettings,
    pub full: bool,
}

impl<'a> EffectCx<'a> {
    pub fn volume(&self) -> Option<&'a PostProcessingComponent> {
        self.post.volume.filter(|_| self.full)
    }

    pub fn runs(&self, gate: Gate, on: bool) -> bool {
        self.full && effect_runs(self.graphics, gate, on)
    }
}

#[derive(Clone, Copy)]
pub struct GradeCx<'a> {
    pub volume: Option<&'a PostProcessingComponent>,
    pub lookup: Option<([[f32; 3]; 2], f32)>,
}

/// What a scene pass reads of the frame, filled by the renderer on the stack's last camera.
pub struct PassCx<'a> {
    pub effect: EffectCx<'a>,
    pub gpu: Gpu<'a>,
    pub timer: &'a GpuTimer,
    pub passes: &'a ChainPasses,
    /// Motion and view depths, which every camera of the stack wrote; `None` when nothing asked.
    pub velocity: Option<&'a wgpu::TextureView>,
    /// The Scene view.
    pub editor: bool,
    /// Frames `velocity` spans.
    pub motion_frames: u32,
    pub key: HistoryKey,
    /// The scene's clock, in seconds.
    pub time: f32,
    /// The volume's picked lens dirt, once loaded.
    pub lens_dirt: Option<Rc<GpuTexture>>,
}

/// What runs on this frame of the view beyond what the settings say.
pub struct HistoryCx<'a> {
    pub effect: EffectCx<'a>,
    pub ssil: bool,
    pub surface_cache: bool,
    pub taa: bool,
    pub volumetric_fog: bool,
}
