//! The engine's own pipeline cache: a driver's is shared by every program on the machine and,
//! once full, keeps nothing from one launch to the next.

mod file;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, Instant};

use crate::device_thread::DeviceThread;

pub const FEATURE: wgpu::Features = wgpu::Features::PIPELINE_CACHE;

/// Another folder; empty: none.
pub const PIPELINES_ENV: &str = "RUSTY_PIPELINE_CACHE";

const QUIET: Duration = Duration::from_secs(2);

/// For the builders, which hold only the device.
static KEPT: Mutex<Vec<Weak<Kept>>> = Mutex::new(Vec::new());

/// The one way to create a pipeline (`gpu-ops`); the descriptor's own `cache` is ignored.
pub trait CachedDevice {
    fn cached_render_pipeline(
        &self,
        desc: &wgpu::RenderPipelineDescriptor<'_>,
    ) -> wgpu::RenderPipeline;
    fn cached_compute_pipeline(
        &self,
        desc: &wgpu::ComputePipelineDescriptor<'_>,
    ) -> wgpu::ComputePipeline;
}

impl CachedDevice for wgpu::Device {
    fn cached_render_pipeline(
        &self,
        desc: &wgpu::RenderPipelineDescriptor<'_>,
    ) -> wgpu::RenderPipeline {
        through_cache(self, |cache| {
            let desc = wgpu::RenderPipelineDescriptor {
                cache,
                ..desc.clone()
            };
            self.create_render_pipeline(&desc)
        })
    }

    fn cached_compute_pipeline(
        &self,
        desc: &wgpu::ComputePipelineDescriptor<'_>,
    ) -> wgpu::ComputePipeline {
        through_cache(self, |cache| {
            let desc = wgpu::ComputePipelineDescriptor {
                cache,
                ..desc.clone()
            };
            self.create_compute_pipeline(&desc)
        })
    }
}

fn through_cache<P>(
    device: &wgpu::Device,
    build: impl FnOnce(Option<&wgpu::PipelineCache>) -> P,
) -> P {
    let kept = lock(&KEPT)
        .iter()
        .filter_map(Weak::upgrade)
        .find(|kept| kept.device == *device);
    let pipeline = build(kept.as_ref().map(|kept| &kept.cache));
    if let Some(kept) = kept {
        kept.built.fetch_add(1, Relaxed);
    }
    pipeline
}

fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Kept {
    device: wgpu::Device,
    cache: wgpu::PipelineCache,
    file: PathBuf,
    maker: u64,
    built: AtomicU64,
    saved: Mutex<Saved>,
}

#[derive(Default)]
struct Saved {
    built: u64,
    /// A cache only grows within a run: one as long as the file's gained nothing.
    len: usize,
}

impl Kept {
    fn save(&self) {
        let mut saved = lock(&self.saved);
        let built = self.built.load(Relaxed);
        if built == saved.built {
            return;
        }
        saved.built = built;
        let Some(data) = self.cache.get_data().filter(|d| d.len() != saved.len) else {
            return;
        };
        match file::write(&self.file, self.maker, &data) {
            Ok(()) => saved.len = data.len(),
            Err(e) => log::info!(
                "[Render] the compiled pipelines are not kept in {}: {e}",
                self.file.display()
            ),
        }
    }
}

pub struct PipelineKeeper {
    kept: Arc<Kept>,
    folder: PathBuf,
    seen: u64,
    quiet_since: Option<Instant>,
    writer: Option<DeviceThread<()>>,
}

impl PipelineKeeper {
    /// Before the device's first pipeline. `None`: no folder, or no such feature.
    pub fn open(device: &wgpu::Device, folder: Option<PathBuf>) -> Option<Self> {
        Self::open_in(device, wanted_folder(folder)?)
    }

    fn open_in(device: &wgpu::Device, folder: PathBuf) -> Option<Self> {
        if !device.features().contains(FEATURE) {
            return None;
        }
        let info = device.adapter_info();
        let file = folder.join(format!("{}.bin", wgpu::util::pipeline_cache_key(&info)?));
        let maker = file::maker(&info);
        let data = file::read(&file, maker, file::MAX_BYTES);
        // SAFETY: `file::read` checks, by our own header's length and hash, that `get_data` gave
        // these bytes to the engine on this machine, adapter and driver.
        let cache = unsafe {
            device.create_pipeline_cache(&wgpu::PipelineCacheDescriptor {
                label: Some("Engine Pipeline Cache"),
                data: data.as_deref(),
                fallback: true,
            })
        };
        let kept = Arc::new(Kept {
            device: device.clone(),
            cache,
            file,
            maker,
            built: AtomicU64::new(0),
            saved: Mutex::new(Saved {
                built: 0,
                len: data.map_or(0, |d| d.len()),
            }),
        });
        let mut all = lock(&KEPT);
        all.retain(|kept| kept.strong_count() > 0);
        all.push(Arc::downgrade(&kept));
        Some(Self {
            kept,
            folder,
            seen: 0,
            quiet_since: None,
            writer: None,
        })
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// A test hook.
    #[doc(hidden)]
    pub fn built(&self) -> u64 {
        self.kept.built.load(Relaxed)
    }

    /// Queues a save once the builds have paused.
    pub fn frame(&mut self) {
        let built = self.kept.built.load(Relaxed);
        if built != self.seen {
            self.seen = built;
            self.quiet_since = Some(Instant::now());
        } else if self.quiet_since.is_some_and(|t| t.elapsed() >= QUIET) {
            self.quiet_since = None;
            self.queue_save();
        }
    }

    fn queue_save(&mut self) {
        if self.writer.is_none() {
            let kept = Arc::clone(&self.kept);
            self.writer = DeviceThread::start("pipeline-cache", move |(), _| kept.save()).ok();
        }
        if let Some(writer) = &self.writer {
            writer.queue(());
        }
    }
}

impl Drop for PipelineKeeper {
    fn drop(&mut self) {
        self.writer = None;
        // A lost device may panic again, which would abort.
        if !std::thread::panicking() {
            self.kept.save();
        }
    }
}

pub fn wanted_folder(folder: Option<PathBuf>) -> Option<PathBuf> {
    folder_or_env(folder, std::env::var_os(PIPELINES_ENV))
}

fn folder_or_env(folder: Option<PathBuf>, env: Option<std::ffi::OsString>) -> Option<PathBuf> {
    match env {
        Some(dir) => (!dir.is_empty()).then(|| PathBuf::from(dir)),
        None => folder,
    }
}

#[cfg(test)]
mod tests;
