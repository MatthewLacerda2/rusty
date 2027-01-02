//! A lightmap bake's own device, made on the bake's thread and dropped with the bake.

#[cfg(feature = "dev")]
pub(super) async fn request(
    adapter: &wgpu::Adapter,
) -> Result<(wgpu::Device, wgpu::Queue), wgpu::RequestDeviceError> {
    adapter.request_device(&descriptor(adapter)).await
}

/// Storage buffers as large as the adapter takes, since a level's triangles pass wgpu's default
/// 128 MiB. No ray queries: it walks in the shader.
fn descriptor(adapter: &wgpu::Adapter) -> wgpu::DeviceDescriptor<'static> {
    wgpu::DeviceDescriptor {
        label: Some("Lightmap Bake Device"),
        required_features: adapter.features() & rusty_gpu::pipelines::cache::FEATURE,
        required_limits: limits(&adapter.limits()),
        memory_hints: wgpu::MemoryHints::MemoryUsage,
        ..Default::default()
    }
}

/// As the renderer's device asks for (`render::setup::limits`).
const BUFFERS_PER_STAGE: u32 = 16;

fn limits(adapter: &wgpu::Limits) -> wgpu::Limits {
    wgpu::Limits {
        max_storage_buffer_binding_size: adapter.max_storage_buffer_binding_size,
        max_buffer_size: adapter.max_buffer_size,
        max_storage_buffers_per_shader_stage: BUFFERS_PER_STAGE,
        ..Default::default()
    }
}

/// A bake's device, for a test.
#[cfg(test)]
pub(super) fn device_or_skip() -> Option<rusty_gpu::test_gpu::Gpu> {
    rusty_gpu::test_gpu::device_asking_or_skip(descriptor)
}

#[cfg(test)]
mod tests {
    use super::limits;

    #[test]
    fn a_bakes_device_takes_the_adapters_buffers_and_no_other_limit_of_its() {
        let adapter = wgpu::Limits {
            max_storage_buffer_binding_size: 4 << 30,
            max_buffer_size: 3 << 30,
            max_bind_groups: 8,
            ..wgpu::Limits::default()
        };
        let asked = limits(&adapter);
        assert_eq!(asked.max_storage_buffer_binding_size, 4 << 30);
        let whole = rusty_gpu::storage_buffer(&asked);
        assert_eq!(whole, 3 << 30, "the lesser of the two");
        let groups = wgpu::Limits::default().max_bind_groups;
        assert_eq!(asked.max_bind_groups, groups);
    }
}
