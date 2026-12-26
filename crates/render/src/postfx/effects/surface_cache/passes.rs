use super::screen::{self, ScreenPasses};
use crate::gpu::fullscreen::Fullscreen;
use crate::gpu::layout_entries::{
    depth_entry, seen_by, storage_entry, uniform_entry, written_entry,
};
use crate::gpu::pipelines::{lazy_compute, LazyCompute, LazyPipeline};
use crate::gpu::shaders::ShaderRegistry;
use crate::postfx::HDR_FORMAT;
use crate::rays::hardware::{self, RayCompute};

/// `cache.wgsl`'s group, every pass's.
pub(super) const FRAME: u32 = 0;
/// Each pass's own.
pub(super) const OWN: u32 = 1;

/// `place.wgsl`'s passes in run order, by what each dispatch covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Step {
    Ask,
    Land,
    Settle,
    Age,
    Plan,
    CountSlots,
    OrderSlots,
    Give,
    Make,
}

impl Step {
    pub(super) const ALL: [Self; 9] = [
        Self::Ask,
        Self::Land,
        Self::Settle,
        Self::Age,
        Self::Plan,
        Self::CountSlots,
        Self::OrderSlots,
        Self::Give,
        Self::Make,
    ];

    fn entry(self) -> &'static str {
        match self {
            Self::Ask => "cs_ask",
            Self::Land => "cs_land",
            Self::Settle => "cs_settle",
            Self::Age => "cs_age",
            Self::Plan => "cs_plan",
            Self::CountSlots => "cs_count_slots",
            Self::OrderSlots => "cs_order_slots",
            Self::Give => "cs_give",
            Self::Make => "cs_make",
        }
    }
}

pub(crate) struct SurfaceCachePasses {
    pub(super) frame: wgpu::BindGroupLayout,
    pub(super) place: wgpu::BindGroupLayout,
    pub(super) light: wgpu::BindGroupLayout,
    pub(super) shown: wgpu::BindGroupLayout,
    pub(super) steps: [LazyCompute; 9],
    pub(super) rays: RayCompute,
    pub(super) view: LazyPipeline,
    pub(super) screen: ScreenPasses,
}

fn layout(
    device: &wgpu::Device,
    label: &str,
    entries: &[wgpu::BindGroupLayoutEntry],
) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries,
    })
}

impl SurfaceCachePasses {
    /// `shade`: `rays::shade`'s layout.
    pub(crate) fn new(
        device: &wgpu::Device,
        registry: &mut ShaderRegistry,
        shade: &wgpu::BindGroupLayout,
    ) -> Self {
        use wgpu::ShaderStages as S;
        let both = S::COMPUTE | S::FRAGMENT;
        let depth = seen_by(depth_entry(1, wgpu::TextureViewDimension::D2), both);
        let entries = [uniform_entry(0, both), depth];
        let frame = layout(device, "Surface Cache Frame Layout", &entries);
        let read = |b| storage_entry(b, S::COMPUTE);
        let placed: Vec<_> = (0..8).map(written_entry).chain([read(8)]).collect();
        let place = layout(device, "Surface Cache Place Layout", &placed);
        let traced = [
            written_entry(0),
            read(1),
            read(2),
            written_entry(3),
            read(4),
            read(5),
        ];
        let light = layout(device, "Surface Cache Light Layout", &traced);
        let read = [0, 1].map(|b| storage_entry(b, S::FRAGMENT));
        let shown = layout(device, "Surface Cache View Layout", &read);

        let module = registry.load(device, "surface_cache/place.wgsl", "Surface Cache Place");
        let steps = Step::ALL.map(|step| {
            let named = ("Surface Cache Place", step.entry());
            lazy_compute(device, &module, named, Some(&[&frame, &place]))
        });
        let file = "surface_cache/rays.wgsl";
        let module = hardware::load(device, registry, file);
        let rays = RayCompute::compute(device, (file, &module), [&frame, &light, shade]);
        let screen = ScreenPasses::new(device, registry, [&frame, &shown]);
        let view = view_pipeline(device, registry, [&frame, &shown]);
        Self {
            frame,
            place,
            light,
            shown,
            steps,
            rays,
            view,
            screen,
        }
    }

    pub(crate) fn lazy_pipelines(&self) -> impl Iterator<Item = &LazyPipeline> {
        self.screen.lazy_pipelines()
    }

    pub(crate) fn lazy_computes(&self) -> impl Iterator<Item = &LazyCompute> {
        self.steps.iter().chain(std::iter::once(self.rays.warmed()))
    }
}

/// Never warmed: only a developer's view mode draws through it.
fn view_pipeline(
    device: &wgpu::Device,
    registry: &mut ShaderRegistry,
    groups: [&wgpu::BindGroupLayout; 2],
) -> LazyPipeline {
    let shader = registry.load(device, "surface_cache/view.wgsl", "Surface Cache View");
    let layout = screen::layout(device, "Surface Cache View", groups);
    LazyPipeline::new(device, move |device| {
        Fullscreen {
            label: "Surface Cache View Pipeline",
            shader: &shader,
            layout: &layout,
            vs: "vs_fullscreen",
            fs: "fs_view",
        }
        .colour(device, &[Some(HDR_FORMAT.into())])
    })
}
