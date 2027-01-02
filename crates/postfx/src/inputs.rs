use rusty_gpu::timing::GpuTimer;

pub struct PostFxContext<'a> {
    pub depth_view: &'a wgpu::TextureView,
    pub skybox: (&'a wgpu::TextureView, &'a wgpu::Sampler),
    pub output: &'a wgpu::TextureView,
    pub timer: &'a GpuTimer,
    pub passes: &'a super::effects::ChainPasses,
}
