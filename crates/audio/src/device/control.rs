use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;

use crate::backend::VoiceMix;
use glam::Vec3;

/// Shared with the audio thread. Relaxed: a field read a buffer late only delays it.
#[derive(Debug, Default)]
pub(super) struct AtomicF32(AtomicU32);

impl AtomicF32 {
    pub(super) fn set(&self, v: f32) {
        self.0.store(v.to_bits(), Ordering::Relaxed);
    }
    pub(super) fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Ordering::Relaxed))
    }
}

/// One voice, shared with the audio thread.
#[derive(Debug, Default)]
pub struct VoiceControl {
    pub(super) gain: AtomicF32,
    pub(super) pan: AtomicF32,
    pub(super) spatial_blend: AtomicF32,
    pub(super) direction: [AtomicF32; 3],
    /// Among those `headphones_3d` filters.
    pub(super) filtered: AtomicBool,
    pub(super) speed: AtomicF32,
    pub(super) doppler: AtomicF32,
    pub(super) paused: AtomicBool,
    /// The low-pass cutoff, in Hz.
    pub(super) low_pass: AtomicF32,
    pub(super) stopped: AtomicBool,
    /// Set by the audio thread when a one-shot reaches its end.
    pub(super) finished: AtomicBool,
}

impl VoiceControl {
    pub fn new(mix: &VoiceMix) -> Arc<Self> {
        let control = Arc::new(Self::default());
        control.set(mix);
        control
    }

    /// Clamps every field into range.
    pub fn set(&self, mix: &VoiceMix) {
        self.gain.set(mix.gain.max(0.0));
        self.pan.set(mix.pan.clamp(-1.0, 1.0));
        self.spatial_blend.set(mix.spatial_blend.clamp(0.0, 1.0));
        let direction = if mix.direction.is_finite() {
            mix.direction
        } else {
            Vec3::ZERO
        };
        for (axis, v) in self.direction.iter().zip(direction.to_array()) {
            axis.set(v);
        }
        self.speed.set(mix.speed.max(0.0));
        let doppler = mix.doppler;
        self.doppler.set(if doppler.is_finite() {
            doppler.max(0.0)
        } else {
            1.0
        });
        self.paused.store(mix.paused, Ordering::Relaxed);
        self.low_pass.set(mix.low_pass);
    }

    pub(super) fn direction(&self) -> Vec3 {
        Vec3::from_array([0, 1, 2].map(|axis| self.direction[axis].get()))
    }

    /// Back to the pan.
    pub(super) fn unfilter(&self) {
        self.filtered.store(false, Ordering::Relaxed);
    }

    /// End the voice at the audio thread's next buffer.
    pub fn stop(&self) {
        self.stopped.store(true, Ordering::Relaxed);
    }

    /// Neither stopped nor run out.
    pub fn is_live(&self) -> bool {
        !self.stopped.load(Ordering::Relaxed) && !self.finished.load(Ordering::Relaxed)
    }
}
