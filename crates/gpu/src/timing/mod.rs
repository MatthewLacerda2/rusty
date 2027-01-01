//! GPU time per render or compute pass, written at its boundaries only (Apple GPUs sample there).
//! Nothing waits on the GPU: a frame with no free readback buffer is not timed, and times pair
//! with frames by index, never by arrival.

mod frame;
mod readback;
mod stamps;
mod times;
mod writes;

use std::cell::{Cell, RefCell};

pub use frame::FrameCost;
use readback::Ring;
pub use stamps::Stamps;
use times::Pair;
pub use times::{GpuPart, GpuTimes};

// Names are `gpu_passes` keys: a new kind adds a row to `docs/api/Debug.md`.
rusty_core::named_enum! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum GpuPass {
        SkyReflection = "sky_reflection",
        Shadows = "shadows",
        Occlusion = "occlusion",
        DepthPrepass = "depth_prepass",
        Ssao = "ssao",
        SsaoBlur = "ssao_blur",
        Ssil = "ssil",
        VolumetricFog = "volumetric_fog",
        Forward = "forward",
        SurfaceCache = "surface_cache",
        SurfaceCacheRays = "surface_cache_rays",
        SurfaceCacheScreen = "surface_cache_screen",
        Ssr = "ssr",
        SsrRays = "ssr_rays",
        SsrTransparentRays = "ssr_transparent_rays",
        RefractionRays = "refraction_rays",
        SsrPyramids = "ssr_pyramids",
        SsrResolve = "ssr_resolve",
        Transparent = "transparent",
        Ribbons = "ribbons",
        ParticleSort = "particle_sort",
        Particles = "particles",
        DepthOfField = "depth_of_field",
        Taa = "taa",
        MotionBlur = "motion_blur",
        LensFlare = "lens_flare",
        PostFx = "post_fx",
        Outline = "outline",
        Ui = "ui",
        RealtimeProbes = "realtime_probes",
    }
}

/// Per frame; `render::timing`'s `budget_gpu_tests` proves the deepest stack fits.
pub const PAIRS: u32 = 256;

pub struct GpuTimer {
    queries: Option<Queries>,
    cpu: frame::CpuFrame,
    charged: Cell<Option<GpuPass>>,
    /// A test hook: pairs asked for.
    #[doc(hidden)]
    pub asked: Cell<u32>,
    /// A test hook.
    #[doc(hidden)]
    pub split_override: Cell<Option<bool>>,
}

struct Queries {
    set: wgpu::QuerySet,
    /// Nanoseconds per timestamp tick (`Queue::get_timestamp_period`).
    period_ns: f64,
    /// Whether a frame is recording; passes outside one go untimed.
    open: Cell<bool>,
    frame: RefCell<Vec<Pair>>,
    overflowed: Cell<bool>,
    ring: Ring,
    ready: Option<GpuTimes>,
}

impl GpuTimer {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        if !device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            return Self::disabled();
        }
        let set = device.create_query_set(&wgpu::QuerySetDescriptor {
            label: Some("GPU Pass Timestamps"),
            ty: wgpu::QueryType::Timestamp,
            count: PAIRS * 2,
        });
        let queries = Queries {
            set,
            period_ns: f64::from(queue.get_timestamp_period()),
            open: Cell::new(false),
            frame: RefCell::new(Vec::new()),
            overflowed: Cell::new(false),
            ring: Ring::new(device, u64::from(PAIRS) * 2),
            ready: None,
        };
        Self {
            queries: Some(queries),
            ..Self::disabled()
        }
    }

    pub fn disabled() -> Self {
        Self {
            queries: None,
            cpu: Default::default(),
            charged: Cell::new(None),
            asked: Cell::new(0),
            split_override: Cell::new(None),
        }
    }

    pub fn splits(&self) -> bool {
        if let Some(split) = self.split_override.get() {
            return split;
        }
        self.queries.as_ref().is_some_and(|q| q.open.get())
    }

    pub fn charge(&self, pass: Option<GpuPass>) -> Option<GpuPass> {
        self.charged.replace(pass)
    }

    pub fn begin_frame(&self, level_change: bool) {
        if !self.cpu.begin(level_change) {
            return;
        }
        if let Some(q) = &self.queries {
            q.frame.borrow_mut().clear();
            q.open.set(true);
        }
    }

    pub fn end_frame(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        if self.cpu.aside {
            return;
        }
        let frame = self.cost().frames.wrapping_add(1);
        if let Some(q) = &mut self.queries {
            q.open.set(false);
            let passes = std::mem::take(q.frame.get_mut());
            if !passes.is_empty() {
                q.ring.resolve_frame(device, queue, &q.set, passes, frame);
            }
            q.collect(device);
        }
        self.cpu.end();
    }

    /// The newest frame's times not yet taken, polling, never waiting.
    pub fn take(&mut self, device: &wgpu::Device) -> Option<GpuTimes> {
        let q = self.queries.as_mut()?;
        q.collect(device);
        q.ready.take()
    }
}

impl Queries {
    fn collect(&mut self, device: &wgpu::Device) {
        let _ = device.poll(wgpu::PollType::Poll);
        let period = self.period_ns;
        if let Some((frame, times)) = self
            .ring
            .read_finished(|ticks, passes| GpuTimes::from_ticks(ticks, passes, period))
        {
            self.ready = Some(GpuTimes { frame, ..times });
        }
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

#[cfg(test)]
#[path = "parts_tests.rs"]
mod parts_tests;
