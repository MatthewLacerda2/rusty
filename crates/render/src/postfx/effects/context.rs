//! What an effect reads of its frame: plain values the renderer fills.

use super::OwnPasses;
use crate::motion::HistoryKey;
use crate::postfx::params::{effect_runs, Gate, PostSource};
use crate::timing::GpuTimer;
use crate::GpuTexture;
use rusty_components::PostProcessingComponent;
use rusty_core::settings::GraphicsSettings;
use std::rc::Rc;

pub(crate) type Gpu<'a> = (&'a wgpu::Device, &'a wgpu::Queue);

#[derive(Clone, Copy)]
pub(crate) struct EffectCx<'a> {
    pub post: PostSource<'a>,
    pub graphics: GraphicsSettings,
    pub full: bool,
}

impl<'a> EffectCx<'a> {
    pub(crate) fn volume(&self) -> Option<&'a PostProcessingComponent> {
        self.post.volume.filter(|_| self.full)
    }

    pub(crate) fn runs(&self, gate: Gate, on: bool) -> bool {
        self.full && effect_runs(self.graphics, gate, on)
    }
}

#[derive(Clone, Copy)]
pub(crate) struct GradeCx<'a> {
    pub volume: Option<&'a PostProcessingComponent>,
    pub lookup: Option<([[f32; 3]; 2], f32)>,
}

/// What a scene pass reads of the frame, filled by the renderer on the stack's last camera.
pub(crate) struct PassCx<'a> {
    pub effect: EffectCx<'a>,
    pub gpu: Gpu<'a>,
    pub timer: &'a GpuTimer,
    pub passes: &'a OwnPasses,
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
pub(crate) struct HistoryCx<'a> {
    pub effect: EffectCx<'a>,
    pub ssil: bool,
    pub surface_cache: bool,
    pub taa: bool,
    pub volumetric_fog: bool,
}
