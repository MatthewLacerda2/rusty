//! The velocity target's format, and the key a view's history is kept under.

use glam::{Mat4, Vec3};
use rusty_scene::{Scene, SceneId};

/// rg NDC motion, b linear view depth (world units; not distance, so depth of field focuses on
/// a plane), a the drawing camera's stack index (0 base).
pub const VELOCITY_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// A half float's largest value: the sky's depth. `SKY_DISTANCE` in `sky/motion.wgsl` mirrors it.
pub const SKY_DISTANCE: f64 = 65504.0;

pub const CLEAR: wgpu::Color = wgpu::Color {
    r: 0.0,
    g: 0.0,
    b: SKY_DISTANCE,
    a: 0.0,
};

/// No `PartialEq`: a floating-origin shift continues a history, moved
/// ([`HistoryKey::continues`], [`HistoryKey::moved_since`]).
#[derive(Clone, Copy, Debug)]
pub struct HistoryKey {
    pub scene: SceneId,
    pub base: Option<u32>,
    pub playing: bool,
    pub cuts: u32,
    pub origin: Vec3,
}

impl HistoryKey {
    pub fn new(scene: &Scene, base: Option<u32>) -> Self {
        Self {
            scene: scene.id(),
            base,
            playing: scene.is_playing(),
            cuts: scene.cameras.cuts.of(base),
            origin: scene.loaded.origin.offset_f32(),
        }
    }

    pub fn continues(&self, last: &Self) -> bool {
        let view = |k: &Self| (k.scene, k.base, k.playing, k.cuts);
        view(self) == view(last)
    }

    /// What a World position drawn under `last` moved by to be drawn under `self`.
    pub fn moved_since(&self, last: &Self) -> Vec3 {
        last.origin - self.origin
    }
}

/// A view-projection kept from before a shift of `by`, for positions drawn after it.
pub fn shifted_view(view_proj: Mat4, by: Vec3) -> Mat4 {
    view_proj * Mat4::from_translation(-by)
}
