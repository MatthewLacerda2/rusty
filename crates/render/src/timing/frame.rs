use super::{FrameCost, GpuTimes};
use crate::Renderer;

impl Renderer {
    pub fn take_gpu_times(&mut self) -> Option<GpuTimes> {
        self.gpu_timer.take(&self.device)
    }

    /// Block until the GPU is done: offline callers only (captures, benches); the live loop never
    /// waits.
    pub fn wait_idle(&self) {
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
    }

    /// Whether this renderer's device takes GPU timestamps: `false` means
    /// [`Renderer::take_gpu_times`] never returns any, not that they are late.
    pub fn times_gpu(&self) -> bool {
        self.gpu_timer.times_gpu()
    }

    pub fn frame_cost(&self) -> FrameCost {
        self.gpu_timer.cost()
    }

    pub fn frame_stages(&self) -> &[(&'static str, f64)] {
        self.gpu_timer.stages()
    }

    pub fn time_stages(&mut self, on: bool) {
        self.gpu_timer.time_stages(on);
    }

    pub(crate) fn lap(&self, stage: &'static str) {
        self.gpu_timer.lap(stage);
    }

    pub(crate) fn is_aside(&self) -> bool {
        self.gpu_timer.is_aside()
    }

    pub fn aside<R>(&mut self, draw: impl FnOnce(&mut Self) -> R) -> R {
        let counters = self.frame_counters;
        let was = self.gpu_timer.set_aside(true);
        let out = crate::gpu::ops::kept(|| draw(self));
        self.gpu_timer.set_aside(was);
        self.frame_counters = counters;
        out
    }
}

#[cfg(test)]
#[path = "frame_tests.rs"]
mod frame_tests;
