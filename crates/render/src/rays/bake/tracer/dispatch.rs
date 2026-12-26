//! The bake's device and what both halves' dispatches share: a chunk a submission, each read
//! back before the next is sent.

use crate::gpu::pipelines::cache::CachedDevice as _;
use std::time::{Duration, Instant};

use super::super::{layout as tree_layout, BakeTree, GpuBakeTree, GROUP};
use super::packing::WORKGROUP;
use crate::gpu::layout_entries::{storage_entry, uniform_entry};
use crate::gpu::ops::{CountedDevice as _, CountedEncoder as _, CountedQueue as _};

/// The io group's index; the tree's is [`GROUP`].
const IO: u32 = 0;

pub(super) fn buffer(
    device: &wgpu::Device,
    label: &str,
    size: u64,
    usage: wgpu::BufferUsages,
) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage,
        mapped_at_creation: false,
    })
}

pub(super) fn entry(binding: u32, b: &wgpu::Buffer) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry {
        binding,
        resource: b.as_entire_binding(),
    }
}

pub(super) fn uniform<T>(device: &wgpu::Device, label: &str) -> wgpu::Buffer {
    let usage = wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST;
    buffer(device, label, size_of::<T>() as u64, usage)
}

pub(super) fn bind(
    device: &wgpu::Device,
    (layout, label): (&wgpu::BindGroupLayout, &str),
    buffers: &[&wgpu::Buffer],
) -> wgpu::BindGroup {
    let entries: Vec<_> = (0..).zip(buffers).map(|(b, buf)| entry(b, buf)).collect();
    device.counted_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &entries,
    })
}

/// An io group's binding.
#[derive(Clone, Copy)]
pub(super) enum Io {
    Uniform,
    Read,
    Write,
}

pub(super) fn io_layout(device: &wgpu::Device, label: &str, io: &[Io]) -> wgpu::BindGroupLayout {
    let stage = wgpu::ShaderStages::COMPUTE;
    let entry = |(binding, kind): (u32, &Io)| match kind {
        Io::Uniform => uniform_entry(binding, stage),
        Io::Read => storage_entry(binding, stage),
        Io::Write => {
            let mut out = storage_entry(binding, stage);
            if let wgpu::BindingType::Buffer { ty, .. } = &mut out.ty {
                *ty = wgpu::BufferBindingType::Storage { read_only: false };
            }
            out
        }
    };
    let entries: Vec<_> = (0..).zip(io).map(entry).collect();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries: &entries,
    })
}

/// `shader`'s `entry` over an io group at [`IO`] and the tree at [`GROUP`].
pub(super) fn pipeline(
    device: &wgpu::Device,
    (io, tree): (&wgpu::BindGroupLayout, &wgpu::BindGroupLayout),
    (shader, entry, label): (&str, &str, &str),
) -> wgpu::ComputePipeline {
    let mut shaders =
        crate::gpu::shaders::ShaderRegistry::new(rusty_shadergen::engine_shader_dir());
    let module = shaders.load(device, shader, label);
    let mut groups = vec![None; GROUP as usize + 1];
    (groups[IO as usize], groups[GROUP as usize]) = (Some(io), Some(tree));
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &groups,
        immediate_size: 0,
    });
    device.cached_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some(label),
        layout: Some(&layout),
        module: &module,
        entry_point: Some(entry),
        compilation_options: Default::default(),
        cache: None,
    })
}

/// The bake's device and its ray tree, shared by both halves' pipelines.
pub(crate) struct Bake {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub tree: GpuBakeTree,
    pub tree_layout: wgpu::BindGroupLayout,
}

impl Bake {
    /// The tree too large for the device is refused with its buffer, size and limit.
    pub fn new(
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        tree: &BakeTree,
    ) -> Result<Self, String> {
        let tree_layout = tree_layout(device);
        let tree =
            GpuBakeTree::upload(device, &tree_layout, tree).map_err(|(name, bytes, limit)| {
                format!("the bake's {name} take {bytes} bytes, past the GPU's {limit}")
            })?;
        Ok(Self {
            device: device.clone(),
            queue: queue.clone(),
            tree,
            tree_layout,
        })
    }

    /// One chunk: `count` invocations of `pipeline` over `group`, then `bytes` of `out` read
    /// back through `staging`, with how long the GPU took.
    pub fn run<T: bytemuck::Pod>(
        &self,
        (pipeline, group): (&wgpu::ComputePipeline, &wgpu::BindGroup),
        count: u32,
        (out, staging): (&wgpu::Buffer, &wgpu::Buffer),
        bytes: u64,
    ) -> Result<(Vec<T>, Duration), String> {
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.counted_compute_pass(&Default::default());
            pass.set_pipeline(pipeline);
            pass.set_bind_group(IO, group, &[]);
            pass.set_bind_group(GROUP, &self.tree.group, &[]);
            pass.dispatch_workgroups(count.div_ceil(WORKGROUP), 1, 1);
        }
        encoder.counted_copy_buffer_to_buffer((out, 0), (staging, 0), bytes);
        let sent = Instant::now();
        self.queue.counted_submit(std::iter::once(encoder.finish()));
        let slice = staging.slice(..bytes);
        let (send, receive) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = send.send(r);
        });
        (self.device.poll(wgpu::PollType::wait_indefinitely()))
            .map_err(|e| format!("the GPU stopped answering: {e}"))?;
        let took = sent.elapsed();
        (receive.recv().map_err(|e| e.to_string())?)
            .map_err(|e| format!("the bake's light could not be read back: {e}"))?;
        let read = {
            let mapped = slice.get_mapped_range().map_err(|e| format!("{e:?}"))?;
            bytemuck::cast_slice::<u8, T>(&mapped).to_vec()
        };
        staging.unmap();
        Ok((read, took))
    }
}
