use std::path::Path;
use std::time::Instant;

use rusty_core::frame_stats::{OcclusionCamera, VideoMemory};
use rusty_core::settings::render_scale::RenderScale;
use rusty_render::{
    gpu_required, readback, GpuTimes, RenderCounters, RenderView, Renderer, ADAPTER_ENV,
    OFFSCREEN_FORMAT, REQUIRE_GPU_ENV,
};
use rusty_scene::{Camera, Scene};

pub fn no_adapter(what: &str) -> Result<(), String> {
    if gpu_required() {
        return Err(format!(
            "{REQUIRE_GPU_ENV}=1 but no GPU or software adapter was found (or none \
             matches {ADAPTER_ENV}, when set) — cannot {what}"
        ));
    }
    log::warn!("[Capture] no GPU/software adapter available — skipping {what}");
    Ok(())
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RenderedFrame {
    pub counters: RenderCounters,
    pub occlusion_cameras: Vec<OcclusionCamera>,
    pub video_memory: Option<VideoMemory>,
    pub cpu_ms: f64,
    pub stages: Vec<(&'static str, f64)>,
    pub gpu: Option<GpuTimes>,
    /// The first frame of a level loaded over another (`FrameCost::level_change`).
    pub level_change: bool,
}

/// Holds a headless budget slot (`rusty_gpu::headless::budget`) while its renderer lives:
/// own one per batch, never per process.
#[derive(Default)]
pub struct CaptureHost {
    renderer: Option<Renderer>,
    view: Option<RenderView>,
    probed: bool,
    pub last_frame: Option<RenderedFrame>,
    pub exposure: Option<f32>,
    pub idle_at: Option<Instant>,
    pub gizmos: bool,
    /// `FrameStats::is_asked`.
    pub asked: bool,
}

impl CaptureHost {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn frame(
        &mut self,
        width: u32,
        height: u32,
        render_scale: RenderScale,
    ) -> Option<(&mut Renderer, &mut RenderView)> {
        let (width, height) = (width.max(1), height.max(1));
        self.renderer(width, height)?;
        let renderer = self.renderer.as_mut()?;
        let view = RenderView::ensure_offscreen(
            &mut self.view,
            &renderer.device,
            OFFSCREEN_FORMAT,
            (width, height),
            render_scale,
        );
        Some((renderer, view))
    }

    pub fn renderer(&mut self, width: u32, height: u32) -> Option<&mut Renderer> {
        if !self.probed {
            self.probed = true;
            let (width, height) = (width.max(1), height.max(1));
            // Built at the first shot's size; later sizes work because the offscreen path reads
            // no size off the renderer's `config`.
            self.renderer = pollster::block_on(Renderer::new_headless(width, height));
            if let Some(r) = self.renderer.as_mut() {
                r.time_stages(true);
            }
        }
        self.renderer.as_mut()
    }

    pub fn draw(
        &mut self,
        scene: &Scene,
        camera: &Camera,
        width: u32,
        height: u32,
    ) -> Result<Option<RenderedFrame>, String> {
        self.draw_recorded(scene, camera, (width, height), || {})
    }

    /// [`CaptureHost::draw`]; `recorded` runs before the GPU wait.
    pub fn draw_recorded(
        &mut self,
        scene: &Scene,
        camera: &Camera,
        (width, height): (u32, u32),
        recorded: impl FnOnce(),
    ) -> Result<Option<RenderedFrame>, String> {
        let scale = self.renderer(width, height).map(|r| r.render_scale(false));
        let (gizmos, asked) = (self.gizmos, self.asked);
        let Some((renderer, view)) = self.frame(width, height, scale.unwrap_or_default()) else {
            no_adapter("draw a capture")?;
            return Ok(None);
        };
        view.game_gizmos = gizmos;
        let target = view
            .color_target_view()
            .ok_or_else(|| "capture view owns no colour target".to_string())?;
        renderer.ask_video_memory(asked);
        renderer.render(view, scene, camera, &target, false);
        recorded();
        let cost = renderer.frame_cost();
        renderer.wait_idle();
        let idle_at = crate::stats::now();
        let exposure = view.settled_exposure(&renderer.device);
        let frame = RenderedFrame {
            counters: renderer.frame_counters,
            occlusion_cameras: renderer.occlusion_cameras.clone(),
            video_memory: renderer.video_memory(),
            cpu_ms: cost.cpu_ms,
            level_change: cost.level_change,
            stages: renderer.frame_stages().to_vec(),
            gpu: renderer.take_gpu_times(),
        };
        self.last_frame = Some(frame.clone());
        self.exposure = exposure;
        self.idle_at = Some(idle_at);
        Ok(Some(frame))
    }

    /// `Harness.Mean`: mean colour (0 to 255) of a rectangle of the last drawn frame, as the
    /// PNG holds it: display-encoded, post effects and tonemapping applied.
    pub fn mean_rgb(&self, x: u32, y: u32, width: u32, height: u32) -> Result<[f64; 3], String> {
        let (Some(renderer), Some(view)) = (self.renderer.as_ref(), self.view.as_ref()) else {
            return Err("capture host has no rendered frame to read".to_string());
        };
        let target = view
            .color_target()
            .ok_or_else(|| "capture view owns no colour target".to_string())?;
        let size = view.size();
        let pixels = readback::read_texture_rgba8(
            &renderer.device,
            &renderer.queue,
            target,
            size.width,
            size.height,
        );
        region_mean(&pixels, (size.width, size.height), (x, y, width, height))
    }

    pub fn write_png(&self, path: impl AsRef<Path>) -> Result<(), String> {
        let (Some(renderer), Some(view)) = (self.renderer.as_ref(), self.view.as_ref()) else {
            return Err("capture host has no rendered frame to write".to_string());
        };
        let target = view
            .color_target()
            .ok_or_else(|| "capture view owns no colour target".to_string())?;
        let size = view.size();
        let pixels = readback::read_texture_rgba8(
            &renderer.device,
            &renderer.queue,
            target,
            size.width,
            size.height,
        );
        readback::write_png(path, size.width, size.height, &pixels)
    }
}

/// The mean of the RGBA8 `pixels` (`size` wide and high) inside `rect` = (x, y, width, height).
fn region_mean(
    pixels: &[u8],
    size: (u32, u32),
    rect: (u32, u32, u32, u32),
) -> Result<[f64; 3], String> {
    let (x, y, width, height) = rect;
    let (x1, y1) = (
        x.saturating_add(width).min(size.0),
        y.saturating_add(height).min(size.1),
    );
    if x >= x1 || y >= y1 {
        return Err(format!(
            "the rectangle {width}x{height} at ({x}, {y}) is empty or outside the {}x{} frame",
            size.0, size.1
        ));
    }
    let mut sum = [0.0f64; 3];
    for row in y..y1 {
        for col in x..x1 {
            let at = (row as usize * size.0 as usize + col as usize) * 4;
            for (channel, total) in sum.iter_mut().enumerate() {
                *total += f64::from(pixels[at + channel]);
            }
        }
    }
    let count = f64::from((x1 - x) * (y1 - y));
    Ok(sum.map(|total| total / count))
}

#[cfg(test)]
#[path = "capture_tests.rs"]
mod capture_tests;

#[cfg(test)]
#[path = "capture_required_tests.rs"]
mod capture_required_tests;
