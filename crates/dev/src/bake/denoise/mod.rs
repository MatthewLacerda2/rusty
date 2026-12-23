use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use glam::Vec3;

use rusty_lighting::lightmap::LightmapDenoiser;
use rusty_scene::lighting::settings::{BakeSettings, Denoiser};

pub mod budget;
pub mod device;
pub mod ffi;

pub use ffi::{INSTALL, RUSTY_OIDN};

fn library() -> Result<&'static ffi::Api, String> {
    static OPENED: Mutex<Option<&'static ffi::Api>> = Mutex::new(None);
    let mut opened = OPENED.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(api) = *opened {
        return Ok(api);
    }
    let explicit = std::env::var_os(RUSTY_OIDN).map(PathBuf::from);
    let api: &'static ffi::Api = Box::leak(Box::new(ffi::Api::open(&ffi::candidates(
        explicit.as_deref(),
    ))?));
    *opened = Some(api);
    Ok(api)
}

/// `device::vram`, with the library found.
pub fn gpu_vram(kinds: &[device::DeviceKind], side: u32) -> u64 {
    device::vram(library().ok(), kinds, side)
}

/// A test hook: OIDN's measurements `expect` it, and its memory tests skip where the library
/// does not open.
pub fn available() -> Result<(), String> {
    library()?.device(Some(1)).map(drop)
}

/// A device, and the thread count it was made with (`None`: OIDN's every core).
type Slot = Option<(Option<u32>, ffi::Device)>;

pub struct Oidn {
    devices: Vec<Mutex<Slot>>,
    next: AtomicUsize,
    charts: AtomicU64,
    nanos: AtomicU64,
    warned: AtomicBool,
    budget: budget::Budget,
    gpu: device::Gpu,
}

impl Default for Oidn {
    fn default() -> Self {
        Self::with_devices(std::thread::available_parallelism().map_or(1, |n| n.get()))
    }
}

impl Oidn {
    pub fn with_devices(count: usize) -> Self {
        Self {
            devices: (0..count.max(1)).map(|_| Mutex::new(None)).collect(),
            next: AtomicUsize::new(0),
            charts: AtomicU64::new(0),
            nanos: AtomicU64::new(0),
            warned: AtomicBool::new(false),
            budget: budget::Budget::default(),
            gpu: device::Gpu::default(),
        }
    }

    pub fn on_gpu(self) -> Self {
        self.gpu.want(&device::DeviceKind::GPUS);
        self
    }

    pub fn used(&self) -> device::Used {
        self.gpu.used()
    }

    pub fn spent(&self) -> (u64, Duration) {
        let nanos = self.nanos.load(Ordering::Relaxed);
        (
            self.charts.load(Ordering::Relaxed),
            Duration::from_nanos(nanos),
        )
    }

    /// One thread a device beside other devices, but a chart past `KEEP_TEXELS` with fewer
    /// charts left than workers takes the idle ones too. A lone device takes OIDN's every core.
    /// Timing decides this, and OIDN's bytes are the same at every count (`tests`).
    fn threads(&self, texels: usize, charts_left: usize) -> Option<u32> {
        let workers = self.devices.len();
        if workers == 1 {
            return None;
        }
        let idle = match texels > ffi::KEEP_TEXELS {
            true => workers.saturating_sub(charts_left.max(1)),
            false => 0,
        };
        Some(1 + idle as u32)
    }

    fn slot(&self) -> MutexGuard<'_, Slot> {
        let start = self.next.fetch_add(1, Ordering::Relaxed);
        let n = self.devices.len();
        let free = (0..n).find_map(|k| self.devices[(start + k) % n].try_lock().ok());
        free.unwrap_or_else(|| {
            let busy = &self.devices[start % n];
            busy.lock().unwrap_or_else(PoisonError::into_inner)
        })
    }

    fn run(
        &self,
        color: &mut [[f32; 3]],
        output: &mut [[f32; 3]],
        size: u32,
        (directional, charts_left): (bool, usize),
    ) -> Result<(), String> {
        let api = library()?;
        if let Some(took) = self.gpu.lightmap(api, color, output, size, directional) {
            self.add_busy(took);
            return Ok(());
        }
        let threads = self.threads(color.len(), charts_left);
        let mut slot = self.slot();
        if slot.as_ref().is_none_or(|(made, _)| *made != threads) {
            // Dropped first, so a slot never holds two devices.
            *slot = None;
            *slot = Some((threads, api.device(threads)?));
        }
        let (_, device) = slot.as_mut().expect("made above");
        let from = Instant::now();
        let ran = device.lightmap(color, output, size, directional);
        self.add_busy(from.elapsed());
        ran
    }

    fn add_busy(&self, took: Duration) {
        self.nanos
            .fetch_add(took.as_nanos() as u64, Ordering::Relaxed);
    }
}

impl LightmapDenoiser for Oidn {
    fn denoise(
        &self,
        image: &mut [Vec3],
        size: u32,
        directional: bool,
        charts_left: usize,
    ) -> Result<(), String> {
        let ask = (directional, charts_left);
        self.budget
            .run(image.len(), || self.clean(image, size, ask))
    }

    fn bake_restarted_on_cpu(&self) {
        self.gpu.leave();
    }
}

impl Oidn {
    fn clean(&self, image: &mut [Vec3], size: u32, ask: (bool, usize)) -> Result<(), String> {
        let directional = ask.0;
        let mut color: Vec<[f32; 3]> = image.iter().map(|v| v.to_array()).collect();
        let mut output = vec![[0.0; 3]; color.len()];
        let ran = self.run(&mut color, &mut output, size, ask);
        if let Err(why) = &ran {
            if !self.warned.swap(true, Ordering::Relaxed) {
                log::warn!("[LightmapBake] OIDN failed on a lightmap, filtering it: {why}");
            }
            return ran;
        }
        if !directional {
            self.charts.fetch_add(1, Ordering::Relaxed);
        }
        for (v, o) in image.iter_mut().zip(output) {
            *v = Vec3::from_array(o);
        }
        Ok(())
    }
}

pub fn lent(settings: &BakeSettings, on_gpu: bool) -> Option<Arc<Oidn>> {
    if settings.denoiser != Denoiser::Oidn {
        return None;
    }
    match library() {
        Ok(_) if on_gpu => Some(Arc::new(Oidn::default().on_gpu())),
        Ok(_) => Some(Arc::new(Oidn::default())),
        Err(why) => {
            log::warn!("[LightmapBake] {}", missing(&why, settings.samples));
            None
        }
    }
}

pub fn missing(why: &str, samples: u32) -> String {
    format!(
        "{why}: filtering instead. To denoise, {INSTALL}. \
         The filter at {samples} samples looks noisier than OIDN; raise Samples \
         (128 or more) or pick the Filter denoiser to silence this."
    )
}

/// A test hook: where it is set, `oidn_is_present_where_ci_requires_it` fails without OIDN.
pub const REQUIRE_OIDN_ENV: &str = "RUSTY_REQUIRE_OIDN";

#[cfg(test)]
mod bake_tests;
#[cfg(test)]
mod budget_tests;
#[cfg(test)]
mod memory_tests;
#[cfg(test)]
mod order_scale_tests;
#[cfg(test)]
mod quality;
#[cfg(test)]
mod quality_tests;
#[cfg(test)]
mod scale_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod threads_tests;
