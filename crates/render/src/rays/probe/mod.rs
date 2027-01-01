//! Traces through a scene's tree on the GPU: given rays (the tests) or one per pixel
//! from a camera, timed (`camera`, `make ray-scene`).

mod camera;
mod counts;

pub use camera::{measure, Clock, Measure};
pub use counts::PerRay;

use crate::gpu::pipelines::cache::CachedDevice as _;
use std::time::Instant;

#[cfg(test)]
use glam::Vec3;
#[cfg(test)]
use wgpu::util::DeviceExt;

#[cfg(test)]
use super::walk::Hit;
use super::{Path, GROUP};
use crate::gpu::ops::{CountedDevice as _, CountedEncoder as _, CountedQueue as _};
use crate::timing::Stamps;

const IO: u32 = 0;
use crate::Renderer;
#[cfg(test)]
use rusty_scene::Scene;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct ProbeHit {
    t: f32,
    slot: u32,
    tri: u32,
    any: u32,
    bary: [f32; 2],
    pad: [f32; 2],
}

fn entry(binding: u32, ty: wgpu::BufferBindingType) -> wgpu::BindGroupLayoutEntry {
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

fn storage(read_only: bool) -> wgpu::BufferBindingType {
    wgpu::BufferBindingType::Storage { read_only }
}

struct Probe {
    io: wgpu::BindGroupLayout,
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

fn probe(r: &Renderer, path: Path, entry_point: &str, io: &[wgpu::BindGroupLayoutEntry]) -> Probe {
    let device = &r.device;
    let mut shaders = crate::gpu::shaders::ShaderRegistry::new(shader_dir());
    let file = ("rt/probe.wgsl", "Ray Probe");
    let module = super::hardware::load_on(device, &mut shaders, file, (path, &[]));
    let io = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Ray Probe"),
        entries: io,
    });
    let rays = r.retained.ray_support.layout(device, path);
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

fn group(
    r: &Renderer,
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
    r.device.counted_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Ray Probe"),
        layout,
        entries: &entries,
    })
}

/// Its milliseconds on `timer` when given and its ticks differ, else on the wall clock.
fn dispatch(
    r: &Renderer,
    p: &Probe,
    (io, tree): (&wgpu::BindGroup, &wgpu::BindGroup),
    n: (u32, u32),
    timer: Option<&Stamps>,
) -> (f64, Clock) {
    let mut encoder = r.device.create_command_encoder(&Default::default());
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
    r.queue.counted_submit(std::iter::once(encoder.finish()));
    r.device.poll(wgpu::PollType::wait_indefinitely()).ok();
    let wall = start.elapsed().as_secs_f64() * 1000.0;
    match timer.and_then(|t| t.read(&r.device)) {
        Some(ms) => (ms, Clock::Gpu),
        None => (wall, Clock::Wall),
    }
}

/// How tall, before its object's scale, each shape is that rays hit in place of a mesh.
pub fn stand_in_heights(r: &mut Renderer, scene: &rusty_scene::Scene) -> Vec<f32> {
    r.extract_scene(scene);
    r.take_rays(scene, Some(u32::MAX));
    r.release_rays();
    let Some(rs) = r.retained.scene(scene.id()) else {
        return Vec::new();
    };
    let worn = rs.objects().filter_map(|(_, o)| rs.ray_meshes.of(o));
    let roots = worn.filter_map(|worn| {
        let tree = rs.ray_meshes.shape(worn.mesh)?.tree();
        tree.nodes.first().copied()
    });
    roots.map(|root| root.hi[1] - root.lo[1]).collect()
}

pub(crate) fn read(r: &Renderer, buffer: &wgpu::Buffer) -> Vec<u8> {
    let staging = r.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Ray Probe Read"),
        size: buffer.size(),
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = r.device.create_command_encoder(&Default::default());
    encoder.counted_copy_buffer_to_buffer((buffer, 0), (&staging, 0), buffer.size());
    r.queue.counted_submit(std::iter::once(encoder.finish()));
    staging.slice(..).map_async(wgpu::MapMode::Read, |_| ());
    r.device.poll(wgpu::PollType::wait_indefinitely()).ok();
    let mapped = staging.slice(..).get_mapped_range();
    mapped.map(|m| m.to_vec()).unwrap_or_default()
}

fn rw(r: &Renderer, label: &str, size: u64) -> wgpu::Buffer {
    r.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: size.max(4),
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    })
}

/// Each ray's closest hit, and whether `trace_any` saw something, from the GPU.
#[cfg(test)]
pub(crate) fn trace(
    r: &mut Renderer,
    scene: &Scene,
    rays: &[(Vec3, Vec3, f32)],
) -> Vec<(Option<Hit>, bool)> {
    trace_tops(r, scene, rays, false)
}

/// [`trace`]; with `moving`, through the group SSR takes for both tops.
#[cfg(test)]
pub(crate) fn trace_tops(
    r: &mut Renderer,
    scene: &Scene,
    rays: &[(Vec3, Vec3, f32)],
    moving: bool,
) -> Vec<(Option<Hit>, bool)> {
    if moving {
        r.take_rays(scene, Some(u32::MAX))
            .expect("the scene was extracted");
        r.release_rays();
    }
    let tree = r.ray_tree(scene).expect("the scene was extracted");
    let path = tree.path().expect("uploaded");
    let io = [entry(0, storage(true)), entry(1, storage(false))];
    let p = probe(r, path, "cs_rays", &io);
    let words: Vec<[f32; 8]> = rays
        .iter()
        .map(|&(o, d, t)| [o.x, o.y, o.z, t, d.x, d.y, d.z, 0.0])
        .collect();
    let input = r
        .device
        .create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Ray Probe Rays"),
            contents: bytemuck::cast_slice(&words),
            usage: wgpu::BufferUsages::STORAGE,
        });
    let out = rw(
        r,
        "Ray Probe Hits",
        (rays.len() * size_of::<ProbeHit>()) as u64,
    );
    let io = group(r, &p.io, &[(0, &input), (1, &out)]);
    let tree = r.retained.scene(scene.id()).and_then(|s| match moving {
        true => s.rays.moving_bind_group().cloned(),
        false => s.rays.bind_group().cloned(),
    });
    let tree = tree.expect("uploaded above");
    let n = ((rays.len() as u32).div_ceil(64), 1);
    dispatch(r, &p, (&io, &tree), n, None);
    let bytes = read(r, &out);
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
