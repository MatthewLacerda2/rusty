//! Traces through a tree on the GPU: given rays (the tests), or one a pixel, timed
//! (`make ray-scene`).

mod counts;

pub use counts::{per_ray, PerRay};

use rusty_gpu::pipelines::cache::CachedDevice as _;
use std::time::Instant;

use glam::Vec3;
use wgpu::util::DeviceExt;

use super::walk::Hit;
use super::{Path, RayTree, Support, GROUP};
use rusty_gpu::ops::{CountedDevice as _, CountedEncoder as _, CountedQueue as _};
use rusty_gpu::timing::Stamps;

const IO: u32 = 0;

type Gpu<'a> = (&'a wgpu::Device, &'a wgpu::Queue);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clock {
    /// Timestamps around the pass: traversal alone.
    Gpu,
    /// Around a submit and its wait: the adapter has no timestamps, or its ticks read equal.
    Wall,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ProbeHit {
    t: f32,
    slot: u32,
    tri: u32,
    any: u32,
    bary: [f32; 2],
    pad: [f32; 2],
}

pub fn entry(binding: u32, ty: wgpu::BufferBindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Buffer {
            ty,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

pub fn storage(read_only: bool) -> wgpu::BufferBindingType {
    wgpu::BufferBindingType::Storage { read_only }
}

pub struct Probe {
    pub io: wgpu::BindGroupLayout,
    pipeline: wgpu::ComputePipeline,
}

#[cfg(test)]
thread_local! {
    /// In place of the engine's shaders.
    pub(super) static SHADERS: std::cell::RefCell<Option<String>> =
        const { std::cell::RefCell::new(None) };
}

fn shader_dir() -> String {
    #[cfg(test)]
    if let Some(dir) = SHADERS.with_borrow(Clone::clone) {
        return dir;
    }
    rusty_shadergen::engine_shader_dir().into()
}

pub fn probe(
    (device, support): (&wgpu::Device, &Support),
    path: Path,
    entry_point: &str,
    io: &[wgpu::BindGroupLayoutEntry],
) -> Probe {
    let mut shaders = rusty_gpu::shaders::ShaderRegistry::new(shader_dir());
    let file = ("rt/probe.wgsl", "Ray Probe");
    let module = super::hardware::load_on(device, &mut shaders, file, (path, &[]));
    let io = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Ray Probe"),
        entries: io,
    });
    let rays = support.layout(device, path);
    let mut groups = vec![None; GROUP as usize + 1];
    (groups[IO as usize], groups[GROUP as usize]) = (Some(&io), Some(rays));
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Ray Probe"),
        bind_group_layouts: &groups,
        immediate_size: 0,
    });
    let pipeline = device.cached_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("Ray Probe"),
        layout: Some(&layout),
        module: &module,
        entry_point: Some(entry_point),
        compilation_options: Default::default(),
        cache: None,
    });
    Probe { io, pipeline }
}

pub fn group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    buffers: &[(u32, &wgpu::Buffer)],
) -> wgpu::BindGroup {
    let entries: Vec<wgpu::BindGroupEntry> = buffers
        .iter()
        .map(|&(binding, b)| wgpu::BindGroupEntry {
            binding,
            resource: b.as_entire_binding(),
        })
        .collect();
    device.counted_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Ray Probe"),
        layout,
        entries: &entries,
    })
}

/// Its milliseconds on `timer` when given and its ticks differ, else on the wall clock.
pub fn dispatch(
    (device, queue): Gpu,
    p: &Probe,
    (io, tree): (&wgpu::BindGroup, &wgpu::BindGroup),
    n: (u32, u32),
    timer: Option<&Stamps>,
) -> (f64, Clock) {
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.counted_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("Ray Probe"),
            timestamp_writes: timer.map(Stamps::writes),
        });
        pass.set_pipeline(&p.pipeline);
        pass.set_bind_group(IO, io, &[]);
        pass.set_bind_group(GROUP, tree, &[]);
        pass.dispatch_workgroups(n.0, n.1, 1);
    }
    if let Some(timer) = timer {
        timer.resolve(&mut encoder);
    }
    let start = Instant::now();
    queue.counted_submit(std::iter::once(encoder.finish()));
    device.poll(wgpu::PollType::wait_indefinitely()).ok();
    let wall = start.elapsed().as_secs_f64() * 1000.0;
    match timer.and_then(|t| t.read(device)) {
        Some(ms) => (ms, Clock::Gpu),
        None => (wall, Clock::Wall),
    }
}

pub fn read((device, queue): Gpu, buffer: &wgpu::Buffer) -> Vec<u8> {
    let staging = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Ray Probe Read"),
        size: buffer.size(),
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.counted_copy_buffer_to_buffer((buffer, 0), (&staging, 0), buffer.size());
    queue.counted_submit(std::iter::once(encoder.finish()));
    staging.slice(..).map_async(wgpu::MapMode::Read, |_| ());
    device.poll(wgpu::PollType::wait_indefinitely()).ok();
    let mapped = staging.slice(..).get_mapped_range();
    mapped.map(|m| m.to_vec()).unwrap_or_default()
}

pub fn rw(device: &wgpu::Device, label: &str, size: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: size.max(4),
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    })
}

/// A test hook: each ray's closest hit, and whether `trace_any` saw something, from the GPU.
/// With `moving`, through the group of both tops.
#[doc(hidden)]
pub fn trace(
    (device, queue): Gpu,
    support: &Support,
    (tree, moving): (&RayTree, bool),
    rays: &[(Vec3, Vec3, f32)],
) -> Vec<(Option<Hit>, bool)> {
    let path = tree.path().expect("uploaded");
    let io = [entry(0, storage(true)), entry(1, storage(false))];
    let p = probe((device, support), path, "cs_rays", &io);
    let words: Vec<[f32; 8]> = rays
        .iter()
        .map(|&(o, d, t)| [o.x, o.y, o.z, t, d.x, d.y, d.z, 0.0])
        .collect();
    let input = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Ray Probe Rays"),
        contents: bytemuck::cast_slice(&words),
        usage: wgpu::BufferUsages::STORAGE,
    });
    let out = rw(
        device,
        "Ray Probe Hits",
        (rays.len() * size_of::<ProbeHit>()) as u64,
    );
    let io = group(device, &p.io, &[(0, &input), (1, &out)]);
    let tree = match moving {
        true => tree.moving_bind_group(),
        false => tree.bind_group(),
    };
    let tree = tree.expect("uploaded above");
    let n = ((rays.len() as u32).div_ceil(64), 1);
    dispatch((device, queue), &p, (&io, tree), n, None);
    let bytes = read((device, queue), &out);
    let hits: &[ProbeHit] = bytemuck::cast_slice(&bytes);
    hits.iter()
        .take(rays.len())
        .map(|h| {
            let hit = (h.tri != super::top::NONE).then_some(Hit {
                t: h.t,
                slot: h.slot,
                tri: h.tri,
                u: h.bary[0],
                v: h.bary[1],
            });
            (hit, h.any != 0)
        })
        .collect()
}
