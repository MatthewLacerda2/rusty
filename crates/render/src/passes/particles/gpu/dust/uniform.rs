use glam::Vec3;

use super::Band;
use rusty_components::particle::{EmitShape, ParticleEmitterComponent};

/// `forward/dust.wgsl`'s `Dust`, byte for byte.
#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct DustUniform {
    unframe: [f32; 16],
    band: [f32; 4],
    life_speed: [f32; 4],
    size_turn: [f32; 4],
    color_min: [f32; 4],
    color_max: [f32; 4],
    shift: [f32; 4],
    info: [u32; 4],
}

/// What a band's uniform takes that the emitter does not hold.
pub(super) struct Frame {
    pub height: u32,
    pub slots: u32,
    pub seed: u32,
    /// The origin shift the stored particles have yet to take.
    pub pending: Vec3,
}

impl DustUniform {
    pub(super) fn new(e: &ParticleEmitterComponent, band: Band, frame: &Frame) -> Self {
        let EmitShape::Dissolve { density } = e.shape else {
            return bytemuck::Zeroable::zeroed();
        };
        let unframe = e.gpu_space().inverse();
        let unframe = match unframe.is_finite() {
            true => unframe,
            false => glam::Mat4::IDENTITY,
        };
        let frames = match e.render.wants_start_frame() {
            true => e.render.flipbook.frames().max(1),
            false => 1,
        };
        let turn = e.rotation;
        Self {
            unframe: unframe.to_cols_array(),
            band: [
                band.from,
                f32::from(u8::from(band.transparent)),
                density,
                frame.height as f32,
            ],
            life_speed: [e.lifetime.min, e.lifetime.max, e.speed.min, e.speed.max],
            size_turn: [
                e.size.min,
                e.size.max,
                turn.min.to_radians(),
                turn.max.to_radians(),
            ],
            color_min: e.color.min,
            color_max: e.color.max,
            shift: frame.pending.extend(e.spread).to_array(),
            info: [
                frame.slots.max(1),
                e.runtime.gpu.steps() as u32 + 1,
                frame.seed,
                frames,
            ],
        }
    }
}
