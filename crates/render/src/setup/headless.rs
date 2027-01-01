use crate::Renderer;

pub(crate) use rusty_gpu::headless::{adapter, budget, OFFSCREEN_FORMAT};

impl Renderer {
    pub async fn new_headless(width: u32, height: u32) -> Option<Self> {
        let permit = budget::acquire_headless();
        Self::new_headless_with(permit, width, height).await
    }

    pub(crate) async fn new_headless_with(
        permit: budget::Permit,
        width: u32,
        height: u32,
    ) -> Option<Self> {
        let width = width.max(1);
        let height = height.max(1);
        let (device, queue) = device().await?;

        // No real swapchain offscreen: only the always-available `Fifo` mode.
        Some(Self::from_parts(
            (device, queue),
            None,
            offscreen_config(width, height),
            vec![wgpu::PresentMode::Fifo],
            Some(permit),
            rusty_core::project::pipelines_folder(),
        ))
    }
}

/// On a device of at most `layers` a texture array.
#[cfg(test)]
pub(crate) fn headless_within(layers: u32) -> Option<Renderer> {
    let permit = budget::acquire_headless();
    let adapter = pollster::block_on(adapter())?;
    let mut asked = super::limits::descriptor(&adapter, WANTED, None);
    asked.required_limits.max_texture_array_layers = layers;
    let gpu = pollster::block_on(adapter.request_device(&asked)).ok()?;
    let modes = vec![wgpu::PresentMode::Fifo];
    let config = offscreen_config(4, 4);
    Some(Renderer::from_parts(
        gpu,
        None,
        config,
        modes,
        Some(permit),
        None,
    ))
}

async fn device() -> Option<(wgpu::Device, wgpu::Queue)> {
    device_with(WANTED).await
}

pub(crate) async fn device_with(wanted: wgpu::Features) -> Option<(wgpu::Device, wgpu::Queue)> {
    let adapter = adapter().await?;
    let descriptor =
        super::limits::descriptor(&adapter, wanted, Some("Headless Screenshot Device"));
    adapter.request_device(&descriptor).await.ok()
}

const WANTED: wgpu::Features = wgpu::Features::TIMESTAMP_QUERY.union(super::limits::OPTIONAL);

/// The adapter every headless device is made on, for a lightmap bake.
#[cfg(feature = "dev")]
pub(crate) use rusty_gpu::headless::adapter as bake_adapter;

/// A lightmap bake's own device, made on the bake's thread and dropped with the bake.
#[cfg(feature = "dev")]
pub(crate) async fn bake_device(
    adapter: &wgpu::Adapter,
) -> Result<(wgpu::Device, wgpu::Queue), wgpu::RequestDeviceError> {
    // It walks in the shader.
    let wanted = WANTED.difference(crate::rays::hardware::FEATURE);
    let descriptor = wgpu::DeviceDescriptor {
        memory_hints: wgpu::MemoryHints::MemoryUsage,
        required_limits: super::limits::bake_limits(&adapter.limits()),
        ..super::limits::descriptor(adapter, wanted, Some("Lightmap Bake Device"))
    };
    adapter.request_device(&descriptor).await
}

fn offscreen_config(width: u32, height: u32) -> wgpu::SurfaceConfiguration {
    wgpu::SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        format: OFFSCREEN_FORMAT,
        width,
        height,
        present_mode: wgpu::PresentMode::Fifo,
        color_space: wgpu::SurfaceColorSpace::Auto,
        alpha_mode: wgpu::CompositeAlphaMode::Auto,
        view_formats: vec![],
        desired_maximum_frame_latency: 2,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn gpu_more_headless_devices_than_the_driver_cap_each_find_an_adapter_in_one_process() {
        const DEVICES: usize = 32;
        let lost = |i: usize| format!("device {i} of {DEVICES} found no adapter");
        {
            let _permit = super::budget::acquire_headless();
            for i in 0..DEVICES - 1 {
                if pollster::block_on(super::device()).is_some() {
                    continue;
                }
                let required =
                    crate::gpu_required() || rusty_gpu::headless::wanted_adapter().is_some();
                assert!(i == 0 && !required, "{}", lost(i));
                return;
            }
        }
        let mut renderer = crate::test_gpu::headless_or_skip(4, 4)
            .unwrap_or_else(|| panic!("{}", lost(DEVICES - 1)));
        let (scene, cam) = (
            rusty_scene::Scene::new(),
            rusty_scene::Camera::new(glam::Vec3::ZERO, -90.0, 0.0),
        );
        let mut view =
            crate::RenderView::offscreen(&renderer.device, super::OFFSCREEN_FORMAT, 4, 4);
        let out = view.color_target_view().unwrap();
        renderer.render(&mut view, &scene, &cam, &out, false);
        let texture = view.color_target().unwrap();
        let px =
            crate::readback::read_texture_rgba8(&renderer.device, &renderer.queue, texture, 4, 4);
        assert!(
            px.chunks(4).all(|p| p[3] == 255),
            "the last device drew no opaque frame"
        );
    }
}

#[cfg(test)]
#[path = "colour_space_tests.rs"]
mod colour_space_tests;
