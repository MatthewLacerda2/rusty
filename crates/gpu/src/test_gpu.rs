//! Test hooks: how a test of a crate below `rusty-render` gets a GPU (`None`: skip). One that
//! needs a whole renderer asks `render::test_gpu`.

use crate::headless::{self, budget};
use crate::ops::{CountedDevice as _, CountedEncoder as _, CountedQueue as _};
use crate::pipelines::cache::CachedDevice as _;

/// A device alone, as the renderer's: its errors end the test.
pub struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    // Declared last: the slot frees after the device.
    _permit: budget::Permit,
}

/// What the modules here use where an adapter has it.
const WANTED: wgpu::Features = wgpu::Features::TIMESTAMP_QUERY
    .union(crate::textures::compressed::FEATURE)
    .union(crate::pipelines::cache::FEATURE);

/// Holds a headless budget slot until dropped: never park it in a static.
pub fn device_or_skip() -> Option<Gpu> {
    device_with_or_skip(WANTED)
}

pub fn device_with_or_skip(wanted: wgpu::Features) -> Option<Gpu> {
    device_asking_or_skip(|adapter| wgpu::DeviceDescriptor {
        required_features: adapter.features() & wanted,
        ..Default::default()
    })
}

/// A device of what `ask` asks the adapter for.
pub fn device_asking_or_skip(
    ask: impl FnOnce(&wgpu::Adapter) -> wgpu::DeviceDescriptor<'static>,
) -> Option<Gpu> {
    let permit = budget::acquire_headless();
    let made = pollster::block_on(async {
        let adapter = headless::adapter().await?;
        let descriptor = wgpu::DeviceDescriptor {
            label: Some("Headless Test Device"),
            ..ask(&adapter)
        };
        adapter.request_device(&descriptor).await.ok()
    });
    let Some((device, queue)) = made else {
        assert!(
            !headless::gpu_required(),
            "{}=1 but no GPU or software adapter gave a device",
            headless::REQUIRE_GPU_ENV
        );
        return None;
    };
    crate::device_errors::watch(&device);
    Some(Gpu {
        device,
        queue,
        _permit: permit,
    })
}

/// Runs `source`'s `main` (`@workgroup_size(1)`) on a 64×2 grid; returns binding 0's 256 `vec4`s.
pub fn run_probe(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    source: wgpu::ShaderSource,
) -> Vec<[f32; 4]> {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source,
    });
    let pipeline = device.cached_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: None,
        layout: None,
        module: &module,
        entry_point: Some("main"),
        compilation_options: Default::default(),
        cache: None,
    });
    let size = 256 * 16;
    let buffer = |usage| {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size,
            usage,
            mapped_at_creation: false,
        })
    };
    let storage = buffer(wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC);
    let staging = buffer(wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST);
    let group = device.counted_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: storage.as_entire_binding(),
        }],
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.counted_compute_pass(&Default::default());
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(crate::ONLY_GROUP, &group, &[]);
        pass.dispatch_workgroups(64, 2, 1);
    }
    encoder.counted_copy_buffer_to_buffer((&storage, 0), (&staging, 0), size);
    queue.counted_submit([encoder.finish()]);
    let slice = staging.slice(..);
    slice.map_async(wgpu::MapMode::Read, |_| {});
    let _ = device.poll(wgpu::PollType::wait_indefinitely());
    let mapped = slice.get_mapped_range().expect("mapped");
    bytemuck::cast_slice(&mapped).to_vec()
}
