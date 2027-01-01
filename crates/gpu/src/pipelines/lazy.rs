use super::cache::CachedDevice as _;
use std::sync::OnceLock;

type Build<P> = Box<dyn Fn(&wgpu::Device) -> P + Send + Sync>;

pub struct LazyPipeline<P = wgpu::RenderPipeline> {
    cell: OnceLock<P>,
    device: wgpu::Device,
    build: Build<P>,
}

pub type LazyCompute = LazyPipeline<wgpu::ComputePipeline>;

impl<P> LazyPipeline<P> {
    pub fn new(
        device: &wgpu::Device,
        build: impl Fn(&wgpu::Device) -> P + Send + Sync + 'static,
    ) -> Self {
        Self {
            cell: OnceLock::new(),
            device: device.clone(),
            build: Box::new(build),
        }
    }

    pub fn get(&self) -> &P {
        self.cell.get_or_init(|| {
            crate::ops::pipeline_built();
            (self.build)(&self.device)
        })
    }

    /// A test hook.
    #[doc(hidden)]
    pub fn is_built(&self) -> bool {
        self.cell.get().is_some()
    }
}

pub fn lazy_compute(
    device: &wgpu::Device,
    module: &wgpu::ShaderModule,
    (label, entry): (&'static str, &'static str),
    groups: Option<&[&wgpu::BindGroupLayout]>,
) -> LazyCompute {
    let layout = groups.map(|groups| {
        let groups: Vec<_> = groups.iter().map(|g| Some(*g)).collect();
        device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(label),
            bind_group_layouts: &groups,
            immediate_size: 0,
        })
    });
    let module = module.clone();
    LazyCompute::new(device, move |device| {
        device.cached_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some(label),
            layout: layout.as_ref(),
            module: &module,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            cache: None,
        })
    })
}
